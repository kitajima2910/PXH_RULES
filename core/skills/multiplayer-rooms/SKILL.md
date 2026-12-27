---
name: multiplayer-rooms
description: >-
  Chơi chung qua mạng cho game web: gửi link là vào phòng, máy người tạo phòng quyết định, mình chạy ngay không chờ mạng, trễ và mất gói vẫn đúng, người thoát thì máy thế chỗ, chống gói tin giả; kèm mã WebRTC và bài thử trên đường truyền xấu. Dùng khi làm multiplayer, phòng chơi, chơi với bạn, chơi online.
---

# Chơi chung qua mạng bằng một link

Dành cho game thời gian thực 2–8 người, chơi với bạn bè. Game theo lượt đơn giản hơn nhiều: chỉ cần kênh `say`, bỏ mục 2. Đấu xếp hạng, có thưởng: **không dùng cách này**, vì máy của một người chơi đang quyết định thắng thua; phải chạy luật trên máy chủ.

Làm sau khi game đã vui với máy. Game mới hiếm khi có người online cùng lúc, nên chơi một mình với máy vẫn là chế độ chính (`game-bots`).

## 1. Điều kiện trước khi viết mã mạng

Luật chạy bước cố định, không dính tới hình (`web-game-gameplay` mục 2). Đối tượng `game` cần đúng các hàm sau:

| Hàm | Việc |
|---|---|
| `players[i].step(code)` | Chạy một bước với một lệnh đã `pack()`. Không đụng tới người khác |
| `players[i].keep()` | Mảng phẳng `[x, y, z, yaw, ...]` chứa **mọi thứ** ảnh hưởng bước sau, kể cả đồng hồ ẩn (nhớ phím bấm sớm, thời gian choáng) |
| `players[i].back(mảng)` | Trở về đúng trạng thái đó |
| `step(lists)` | Một bước của cả trận; `lists[i]` là 0–2 lệnh của người i. Rồi xét chạm, điểm, giờ |
| `shared()`, `setShared(v)` | Phần chung: tỉ số, bóng, cờ, đồng hồ, pha trận |
| `concerns(v, seat)` | Phần chung đang nói về chính người này (họ cầm bóng): dùng tin mới nhất |
| `events` | Việc xảy ra trong bước, có `who`, `victim`: để phát tiếng, hiệu ứng |

`keep()` thiếu một biến là lỗi khó tìm nhất: khách giật nhẹ mỗi lần chỉnh. Bài thử `keep và back` ở mục 4 bắt lỗi này, chạy nó qua **mọi** động tác của game.

## 2. Ai quyết định gì

| Phần | Cách làm |
|---|---|
| Trận thật | Chỉ có một, trên máy chủ phòng. Khách gửi **lệnh bấm**, không bao giờ gửi vị trí hay điểm |
| Mình | Chạy ngay bằng cùng luật. Chủ phòng báo khác thì về chỗ đó, chạy lại các lệnh chưa xác nhận, hình trượt dần về |
| Người khác | Vẽ trễ 100–250 ms, ở giữa hai hình đã nhận |
| Trúng, chạm | Xét theo vị trí mà người bấm **đang nhìn thấy** (`host.seen`), lùi tối đa 0,45 giây |
| Mất gói | Kênh trận không gửi lại; mỗi gói mang mọi lệnh và sự kiện chưa được xác nhận |
| Im 3 giây | Máy chơi thay; quay lại thì lấy lại chỗ. Vào giữa trận thì thế chỗ một máy |
| Chủ phòng thoát | Báo rõ rồi về sảnh; 10 giây không có tin cũng coi là thoát |

```js
// file: src/net/wire.js
// Một lệnh của người chơi là một số nguyên: hướng (10 bit), độ mạnh (4 bit), hai nút.
const TURN = 1024, TAU = Math.PI * 2
export const pack = ({ x = 0, z = 0, a = false, b = false }) => {
  const l = Math.min(1, Math.hypot(x, z)), dir = Math.round((Math.atan2(x, z) / TAU) * TURN + TURN) % TURN
  return (l < 0.03 ? 0 : dir | (Math.max(1, Math.round(l * 15)) << 10)) | (a ? 1 << 14 : 0) | (b ? 1 << 15 : 0)
}
export const unpack = (n) => {
  const l = ((n >> 10) & 15) / 15, dir = ((n & (TURN - 1)) / TURN) * TAU
  return { x: Math.sin(dir) * l, z: Math.cos(dir) * l, a: !!(n & (1 << 14)), b: !!(n & (1 << 15)) }
}
export const isCommand = (n) => Number.isInteger(n) && n >= 0 && n < 65536
export const write = (v) => JSON.stringify(v, (k, x) => (typeof x === 'number' ? Math.round(x * 1e4) / 1e4 : x))
/** Trả null cho mọi thứ không phải object JSON, hoặc quá dài. */
export function read(text, most = 16000) {
  if (typeof text !== 'string' || text.length > most) return null
  try { const v = JSON.parse(text); return v && typeof v === 'object' && !Array.isArray(v) ? v : null } catch { return null }
}
```

```js
// file: src/net/host.js
import { isCommand, read, write } from './wire.js'
/** Tính bằng bước luật (60 bước = 1 giây). every: gửi hình trận; back: lùi tối đa khi xét trúng; hold: hết lệnh thì chờ; away: im lâu thì máy chơi thay. */
export const NET = { every: 3, back: 27, hold: 30, away: 180, most: 12 }

/** Trận thật, chạy trên máy người tạo phòng. bot(seat, game) trả về một lệnh, chơi mọi ghế trống. */
export function createHost({ game, bot, round = 1 }) {
  const guests = new Map(), past = new Map()
  let tick = 0, count = 0, log = []

  /** Lệnh của khách cho bước này. Mỗi lệnh di chuyển họ đúng một bước, ở đây cũng như trên máy họ. */
  function take(g, seat) {
    if (++g.quiet > NET.away) g.away = true
    if (g.away) return [bot(seat, game)]
    if (!g.queue.length) return ++g.empty > NET.hold ? [0] : []
    g.empty = 0; g.low = Math.min(g.low, g.queue.length)
    let n = 1
    if (++g.count >= 60) { if (g.low > 2) n = 2; g.count = 0; g.low = 99 } // luôn thừa lệnh: đuổi kịp từng chút
    if (g.queue.length > NET.most) n = 2
    if ((g.credit = Math.min(NET.most, g.credit + 1)) < n) n = 1 // gửi dồn lệnh không chạy nhanh hơn được
    const list = g.queue.splice(0, n); g.credit -= n
    g.last = list.at(-1).seq; g.view = list.at(-1).view
    return list.map((q) => q.c)
  }
  const host = {
    game, round, get tick() { return tick },
    /** Vị trí của `target` như người ở ghế `seat` ĐANG NHÌN THẤY. Luật dùng khi xét chạm, trúng. */
    seen(seat, target) {
      const g = guests.get(seat), now = game.players[target].keep()
      return g && !g.away ? past.get(Math.max(tick - NET.back, Math.min(tick, Math.round(g.view))))?.[target] ?? now : now
    },
    sit(seat, send) { guests.set(seat, { send, queue: [], last: -1, view: tick, got: count, quiet: 0, empty: 0, low: 99, count: 0, credit: 0, away: false }) },
    rise(seat) { guests.delete(seat) },
    away: (seat) => !!guests.get(seat)?.away,
    /** Gói tin của khách. Không tin bất cứ thứ gì trong đó. */
    receive(seat, text) {
      const g = guests.get(seat), d = g && read(text)
      if (!d || d.r !== round || !Number.isSafeInteger(d.n) || d.n < 0 || !Array.isArray(d.c) || !d.c.length || d.c.length > 90 || !d.c.every(isCommand)) return
      const newest = d.n + d.c.length - 1
      g.quiet = 0
      if (g.away) { g.away = false; g.queue.length = 0; g.last = Math.max(g.last, newest - 2) }
      if (Number.isInteger(d.e) && d.e > g.got && d.e <= count) g.got = d.e
      const view = Number.isFinite(d.v) ? d.v : tick
      d.c.forEach((c, i) => { const seq = d.n + i; if (seq > (g.queue.at(-1)?.seq ?? g.last)) g.queue.push({ seq, c, view: view - (newest - seq) }) })
      if (g.queue.length > 60) g.queue.splice(0, g.queue.length - 6)
    },
    /** own: { ghế: lệnh } của người ngồi ngay máy này. */
    step(own = {}) {
      tick++
      game.step(game.players.map((p, seat) => (guests.has(seat) ? take(guests.get(seat), seat) : [own[seat] ?? bot(seat, game)])))
      past.set(tick, game.players.map((p) => p.keep())); past.delete(tick - 64)
      for (const e of game.events) log.push([++count, tick, { ...e }])
      if (log.length > 300) log = log.slice(-240)
      if (tick % NET.every) return
      const p = game.players.map((x) => x.keep()), s = game.shared()
      for (const g of guests.values()) g.send(write({ r: round, n: tick, a: g.last, e: log.filter((e) => e[0] > g.got).slice(0, 40), p, s }))
    },
  }
  return host
}
```

```js
// file: src/net/guest.js
import { read, write } from './wire.js'
const clamp = (v, a, b) => Math.max(a, Math.min(b, v)), mix = (a, b, k) => a + (b - a) * k, JUMP = 3
const near = (a, b) => a.every((v, i) => (typeof v === 'number' ? Math.abs(v - b[i]) < 0.03 : JSON.stringify(v) === JSON.stringify(b[i])))

/** Bản sao trận đấu trên máy khách: mình chạy ngay, người khác vẽ trễ một chút giữa hai hình đã nhận. */
export function createGuest({ game, seat, send, round = 1 }) {
  const me = game.players[seat], snaps = [], waiting = [], pend = []
  let seq = -1, now = 0, play = null, lo = 0, hi = 0, spare = 0, got = 0, newest = null
  const g = { game, seat, round, quiet: 0, fixed: 0, events: [], off: [0, 0, 0], get view() { return play ?? 0 }, receive, step }

  /** Chủ phòng đã làm tới lệnh `a`: có đúng chỗ mình tưởng không? Sai thì về đó rồi chạy lại các lệnh sau. */
  function correct(a, real) {
    let was = null
    while (pend.length && pend[0].seq <= a) was = pend.shift()
    if (was?.seq === a && near(was.state, real)) return
    const shown = me.keep().slice(0, 3).map((v, i) => v + g.off[i])
    me.back(real)
    for (const p of pend) { me.step(p.c); p.state = me.keep() }
    const at = me.keep(), d = shown.map((v, i) => v - at[i])
    g.off = Math.hypot(...d) > JUMP ? [0, 0, 0] : d // hình trượt dần về chỗ đúng, không giật
    g.fixed++
  }
  function receive(text) {
    const s = read(text, 64000)
    if (!s || s.r !== round || !Array.isArray(s.p) || s.p.length !== game.players.length) return
    g.quiet = 0
    for (const e of s.e ?? []) if (e[0] > got) { got = e[0]; waiting.push(e) }
    if (newest && s.n <= newest.n) return // gói tới muộn
    const late = now - s.n
    if (!newest || Math.abs(late - lo) > 60) lo = hi = late
    else { lo = Math.min(lo + Math.max(0.01, (late - lo) * 0.05), late); hi = Math.max(hi - 0.05, late) }
    newest = s; snaps.push(s); if (snaps.length > 40) snaps.shift()
    correct(s.a, s.p[seat])
  }
  function others() {
    spare = play > newest.n ? Math.min(6, spare + 0.5) : Math.max(0, spare - 0.005) // hết hình để vẽ: lùi thêm một chút
    const want = now - lo - clamp(hi - lo + 4 + spare, 6, 16)
    play = play == null || Math.abs(want - play) > 40 ? want : play + 1 + clamp((want - play) * 0.1, -0.5, 0.5)
    while (snaps.length > 1 && snaps[1].n <= play) snaps.shift()
    const a = snaps[0], b = snaps[1] ?? a, k = a === b ? 0 : clamp((play - a.n) / (b.n - a.n), 0, 1)
    game.players.forEach((p, i) => {
      if (i === seat) return
      const u = a.p[i], v = b.p[i], s = [...u]
      if (Math.hypot(u[0] - v[0], u[2] - v[2]) < JUMP) {
        for (let j = 0; j < 3; j++) s[j] = mix(u[j], v[j], k)
        s[3] = u[3] + Math.atan2(Math.sin(v[3] - u[3]), Math.cos(v[3] - u[3])) * k // góc quay đi đường ngắn
      }
      p.back(s)
    })
    const mine = [newest, a].some((s) => game.concerns?.(s.s, seat))
    game.setShared((mine ? newest : a).s) // chuyện của chính mình thì theo tin mới nhất
    for (let i = 0; i < waiting.length; i++) {
      const [, t, e] = waiting[i]
      if (t <= play || e.who === seat || e.victim === seat) { g.events.push(e); waiting.splice(i--, 1) }
    }
  }
  /** Mỗi bước luật gọi một lần với lệnh đã pack(). Vẽ mình ở keep() + off. */
  function step(code) {
    now++; g.quiet++; g.events.length = 0; g.off = g.off.map((v) => v * 0.86)
    if (!newest) return
    me.step(code); pend.push({ seq: ++seq, c: code, state: me.keep() }); if (pend.length > 80) pend.shift()
    others()
    if (seq % 2) send(write({ r: round, n: pend[0].seq, c: pend.map((p) => p.c), e: got, v: play })) // gửi lại mọi lệnh chưa được xác nhận
  }
  return g
}
```

- Trong luật, chỗ xét trúng: `const at = game.seen?.(seat, target) ?? players[target].keep()`, và gán `game.seen = host.seen` khi mở phòng.
- Hoạt ảnh tay, tiếng của mình phát ngay lúc bấm; **kết quả** (trúng hay không) chờ chủ phòng.
- Đếm ngược: mọi người phải bắt đầu ở cùng một bước của trận. Khách tính lệnh `n` sẽ được thực hiện `n - a` bước sau hình mới nhất.
- Trễ nhiều vẫn thiệt lúc tranh nhau: đo bằng máy đấu máy và nói thật với người chơi.

## 3. Nối hai máy

WebRTC nối thẳng, máy chủ chỉ chuyển một lời mời và một lời đáp. Hai kênh: `talk` chắc chắn tới (vào phòng, đổi chỗ, kết quả), `game` tới ngay hoặc bỏ (trận).

```js
// file: src/net/link.js
import { read } from './wire.js'
const LETTERS = 'ABCDEFGHJKMNPQRSTUVWXYZ23456789', wait = (ms) => new Promise((r) => setTimeout(r, ms))
export class RoomError extends Error {}
const WORDS = { 404: 'Không thấy phòng này. Phòng đã đóng hoặc mã bị gõ nhầm.', 429: 'Phòng đang đông hoặc bấm nhanh quá. Đợi một phút rồi thử lại.' }
const NOWAY = 'Hai máy không nối được với nhau. Thử đổi mạng (ví dụ từ 4G sang Wi-Fi) rồi vào lại.'

/** 8 chữ và số không nhầm với nhau. Mã này là chìa khóa của phòng nên phải lấy từ crypto. */
export function newCode() { let s = ''; while (s.length < 8) for (const b of crypto.getRandomValues(new Uint8Array(8))) if (b < 248 && s.length < 8) s += LETTERS[b % 31]; return s }
/** Đọc mã người chơi gõ hoặc dán: chữ thường, có dấu cách, cả link. '' khi không phải mã. */
export function cleanCode(text) { const t = String(text ?? '').trim(), s = (/room=([^&\s]+)/i.exec(t)?.[1] ?? t).toUpperCase().replace(/[\s-]/g, ''); return s.length === 8 && [...s].every((c) => LETTERS.includes(c)) ? s : '' }

const caller = (url, get) => async (body, o = {}) => {
  let r, d
  try { r = await get(url, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), ...(o.keepalive ? o : { signal: AbortSignal.timeout(12000) }) }); d = await r.json() } catch { throw Object.assign(new RoomError('Không gọi được máy chủ ghép phòng. Kiểm tra mạng rồi thử lại.'), { status: 0 }) }
  if (!r.ok || !d.ok) throw Object.assign(new RoomError(WORDS[r.status] ?? 'Máy chủ ghép phòng đang bận. Thử lại sau ít phút.'), { status: r.status })
  return d
}
const within = (promise, ms) => { let t; return Promise.race([promise, new Promise((_, no) => { t = setTimeout(() => no(new RoomError(NOWAY)), ms) })]).finally(() => clearTimeout(t)) }
/** Gom đủ địa chỉ rồi mới gửi: chỉ cần một lời mời và một lời đáp. */
async function described(pc) {
  if (pc.iceGatheringState !== 'complete') await Promise.race([wait(2500), new Promise((r) => pc.addEventListener('icegatheringstatechange', () => pc.iceGatheringState === 'complete' && r()))])
  return pc.localDescription.sdp
}
/** Một đường nối có hai kênh. say(object): chắc chắn tới, đúng thứ tự (vào phòng, kết quả). shoot(text): tới ngay hoặc thôi (trận đấu). */
function createLink(pc) {
  const ch = {}, early = []
  let over = false, ready, on = {}
  const open = new Promise((r) => { ready = r })
  const link = {
    open, get on() { return on }, set on(v) { on = v; while (on.say && early.length) on.say(early.shift()) },
    say(d) { if (ch.talk?.readyState === 'open') ch.talk.send(JSON.stringify(d)) },
    shoot(t) { if (ch.game?.readyState === 'open' && ch.game.bufferedAmount < 60000) ch.game.send(t) },
    close() { if (!over) { over = true; pc.close() } },
    use(c) {
      ch[c.label] = c
      const up = () => { if (ch.talk?.readyState === 'open' && ch.game?.readyState === 'open') ready() }
      c.onmessage = (e) => { if (c.label === 'game') return on.shot?.(e.data); const d = read(e.data, 4000); if (!d) return; if (on.say) on.say(d); else if (early.length < 9) early.push(d) } // lời đầu có thể tới trước khi có người nghe
      c.onopen = up; c.onclose = gone; up()
    },
  }
  function gone() { if (!over) { link.close(); on.gone?.() } }
  pc.addEventListener('connectionstatechange', () => { if (pc.connectionState === 'failed' || pc.connectionState === 'closed') gone() })
  return link
}
/** on: { link(link), lost(lời báo) }. Đặt room.busy = true khi đang đấu để hỏi máy chủ thưa hơn. ice: danh sách STUN, TURN. */
export async function openRoom({ url, on, ice = [{ urls: 'stun:stun.cloudflare.com:3478' }], fetch: get = (...a) => fetch(...a) }) {
  if (!globalThis.RTCPeerConnection) throw new RoomError('Trình duyệt này không chơi chung được. Hãy dùng Chrome, Edge, Firefox hoặc Safari mới.')
  const call = caller(url, get), code = newCode(), { key } = await call({ action: 'open', code }), me = { code, id: 'host', key }
  let over = false, misses = 0
  const room = { code, busy: false, close() { if (over) return; over = true; call({ action: 'close', ...me }, { keepalive: true }).catch(() => {}) } }
  async function answer({ from, sdp }) {
    const pc = new RTCPeerConnection({ iceServers: ice }), link = createLink(pc)
    pc.addEventListener('datachannel', (e) => link.use(e.channel))
    try {
      await pc.setRemoteDescription({ type: 'offer', sdp }); await pc.setLocalDescription(await pc.createAnswer())
      await call({ action: 'send', ...me, to: from, kind: 'answer', sdp: await described(pc) }); await within(link.open, 20000)
      if (over) link.close(); else on.link(link)
    } catch (e) { console.warn('Một người vào phòng không được:', e.message); link.close() }
  }
  ;(async () => {
    while (!over) {
      try { const d = await call({ action: 'poll', ...me }); misses = 0; if (!over) for (const m of d.mail) if (m.kind === 'offer') answer(m) } catch (e) { if (e.status === 403 || e.status === 404) { if (!over) { over = true; on.lost?.('Phòng đã hết hạn. Hãy tạo phòng mới.') } return } misses++ }
      await wait(Math.min(15000, (room.busy ? 4000 : 1300) * (1 + misses)))
    }
  })()
  return room
}
export async function joinRoom({ url, code, ice = [{ urls: 'stun:stun.cloudflare.com:3478' }], fetch: get = (...a) => fetch(...a) }) {
  if (!globalThis.RTCPeerConnection) throw new RoomError('Trình duyệt này không chơi chung được. Hãy dùng Chrome, Edge, Firefox hoặc Safari mới.')
  const call = caller(url, get), { id, key } = await call({ action: 'join', code }), me = { code, id, key }, pc = new RTCPeerConnection({ iceServers: ice }), link = createLink(pc)
  try {
    link.use(pc.createDataChannel('talk')); link.use(pc.createDataChannel('game', { ordered: false, maxRetransmits: 0 }))
    await pc.setLocalDescription(await pc.createOffer()); await call({ action: 'send', ...me, kind: 'offer', sdp: await described(pc) })
    let sdp = null
    for (const end = Date.now() + 25000; !sdp;) {
      if (Date.now() > end) throw new RoomError('Chủ phòng không trả lời. Nhờ bạn ấy mở lại trang game rồi thử lại.')
      sdp = (await call({ action: 'poll', ...me })).mail.find((m) => m.kind === 'answer')?.sdp; if (!sdp) await wait(700)
    }
    await pc.setRemoteDescription({ type: 'answer', sdp }); await within(link.open, 20000)
    call({ action: 'close', ...me }).catch(() => {}) // đã nối thẳng, trả chỗ trong hộp thư
    return link
  } catch (e) { link.close(); throw e instanceof RoomError ? e : new RoomError(NOWAY, { cause: e }) }
}
```

```js
// file: server/rooms.js
// Máy chủ ghép phòng: chỉ chuyển lời mời và lời đáp, không thấy trận đấu. Mọi phòng nằm trong bộ nhớ của MỘT tiến trình.
const CODE = /^[A-HJKMNP-Z2-9]{8}$/, KINDS = ['offer', 'answer']
const secret = () => [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join('')
const LIMIT = { rooms: 2000, peers: 12, text: 20000, waiting: 40, silent: 60_000, age: 3 * 3600_000 }

/** handle(body) -> { status, body }. Đặt sau giới hạn số lần gọi theo IP. */
export function createRooms({ clock = Date.now } = {}) {
  const rooms = new Map(), no = (status) => ({ status, body: { ok: false } }), yes = (body = {}) => ({ status: 200, body: { ok: true, ...body } })
  const clean = () => { const t = clock(); for (const [k, r] of rooms) if (t - r.heard > LIMIT.silent || t - r.born > LIMIT.age) rooms.delete(k) }
  return function handle(b) {
    if (!b || typeof b !== 'object' || !CODE.test(String(b.code))) return no(400)
    clean()
    if (b.action === 'open') {
      if (rooms.has(b.code)) return no(409)
      if (rooms.size >= LIMIT.rooms) return no(503)
      const key = secret(); rooms.set(b.code, { born: clock(), heard: clock(), next: 1, peers: new Map([['host', { key, box: [] }]]) }); return yes({ key })
    }
    const room = rooms.get(b.code)
    if (!room) return no(404)
    if (b.action === 'join') {
      if (room.peers.size >= LIMIT.peers) return no(429)
      const id = 'p' + room.next++, key = secret(); room.peers.set(id, { key, box: [] }); return yes({ id, key })
    }
    const me = room.peers.get(b.id)
    if (!me || me.key !== b.key) return no(403)
    if (b.id === 'host') room.heard = clock()
    if (b.action === 'poll') { const mail = me.box.splice(0); return yes({ mail }) }
    if (b.action === 'close') { if (b.id === 'host') rooms.delete(b.code); else room.peers.delete(b.id); return yes() }
    if (b.action === 'send') {
      const to = room.peers.get(b.id === 'host' ? b.to : 'host') // khách chỉ nói được với chủ phòng
      if (!to || to === me || !KINDS.includes(b.kind) || typeof b.sdp !== 'string' || b.sdp.length > LIMIT.text) return no(400)
      if (to.box.length >= LIMIT.waiting) return no(429)
      to.box.push({ from: b.id, kind: b.kind, sdp: b.sdp }); return yes()
    }
    return no(400)
  }
}
```

- `createRooms()` giữ phòng trong bộ nhớ, nên chỉ đúng khi có **một** tiến trình: máy chủ Node, hoặc một Durable Object cho mỗi mã phòng. Pages Functions, Vercel chạy nhiều bản: chuyển `rooms` sang cơ sở dữ liệu nhất quán (Postgres). Không dùng KV: ghi xong nơi khác đọc chưa thấy.
- Đọc body tối đa 30 KB, giới hạn số lần gọi theo IP: khoảng 120 lần mỗi phút, riêng `join` 20 lần (`cloudflare-neon-api` mục 4).
- **TURN:** một số mạng 4G, công ty chặn nối thẳng. Không có TURN thì các cặp đó không chơi được; game phải nói rõ và khuyên đổi mạng. Khóa TURN ngắn hạn cấp từ máy chủ, không để trong mã game.
- Nối thẳng nghĩa là hai người biết địa chỉ IP của nhau. Vì vậy chỉ dùng cho bạn bè có link, không tự ghép người lạ, và ghi trong trang riêng tư.
- Link dạng `#room=MÃ`: phần sau `#` không gửi lên máy chủ. Tên người chơi hiện bằng `textContent`, cắt độ dài.
- Lời đầu tiên phải có số phiên bản giao thức; khác nhau thì báo "hãy tải lại trang", không cho vào.
- `crypto` và WebRTC cần https, trừ `localhost`. Thử điện thoại: tạo phòng trên máy tính, mở link bằng địa chỉ mạng nhà.

Vòng lặp của khách, mỗi bước luật: `guest.step(pack(lệnh))`, rồi phát `guest.events`. Vẽ mình ở `keep()` cộng `guest.off`. `guest.quiet > 600` là mất chủ phòng. Máy tính chuyển tab thì `requestAnimationFrame` dừng: chủ phòng chạy tiếp trận bằng đồng hồ trong Web Worker.

## 4. Bài thử, chạy không cần trình duyệt

Chép file này, thay `createTag` và `bot` bằng luật và máy chơi thật. Giữ nguyên mức trễ 150 ms mỗi chiều và mất 3% gói.

```js
// file: tests/net.test.mjs
import test from 'node:test'
import assert from 'node:assert/strict'
import { NET, createHost } from '../src/net/host.js'
import { createGuest } from '../src/net/guest.js'
import { isCommand, pack, read, unpack, write } from '../src/net/wire.js'

// Trò đuổi bắt nhỏ, đủ để thử mạng. Thay bằng luật thật của game: cùng các hàm keep, back, step, shared, setShared.
const WALL = { x0: -2, x1: 2, z0: -2, z1: 2 }, inWall = (x, z) => x > WALL.x0 && x < WALL.x1 && z > WALL.z0 && z < WALL.z1
function createPlayer(x, z) {
  const p = { x, y: 0, z, yaw: 0, vx: 0, vz: 0 }
  p.step = (code) => {
    const c = unpack(code); p.vx += (c.x * 6 - p.vx) * 0.2; p.vz += (c.z * 6 - p.vz) * 0.2; if (c.x || c.z) p.yaw = Math.atan2(c.x, c.z)
    const x = Math.max(-15, Math.min(15, p.x + p.vx / 60)), z = Math.max(-15, Math.min(15, p.z + p.vz / 60)); if (inWall(x, z)) { p.vx = p.vz = 0 } else { p.x = x; p.z = z }
  }
  p.keep = () => [p.x, p.y, p.z, p.yaw, p.vx, p.vz]; p.back = (s) => { [p.x, p.y, p.z, p.yaw, p.vx, p.vz] = s }
  return p
}
function createTag() {
  const g = { players: [[-8, -8], [8, 8], [8, -8], [-8, 8]].map((a) => createPlayer(...a)), events: [], it: 0, safe: 60, score: [0, 0, 0, 0], total: 0, tries: [0, 0, 0, 0], seen: null }
  g.shared = () => ({ it: g.it, safe: g.safe, score: [...g.score] }); g.setShared = (s) => { g.it = s.it; g.safe = s.safe; g.score = [...s.score] }; g.concerns = (s, seat) => s.it === seat
  g.step = (lists) => {
    g.events.length = 0; g.players.forEach((p, i) => lists[i].forEach(p.step)); if (g.safe > 0) g.safe--
    if (g.safe <= 0 && lists[g.it].some((c) => unpack(c).a)) { g.tries[g.it]++; const me = g.players[g.it]
      for (const i of [0, 1, 2, 3]) if (i !== g.it) { const s = g.seen?.(g.it, i) ?? g.players[i].keep(); if (Math.hypot(s[0] - me.x, s[2] - me.z) < 1.2) { g.score[g.it]++; g.events.push({ type: 'tag', n: ++g.total, who: g.it, victim: i }); g.it = i; g.safe = 60; break } } }
  }
  return g
}
const bot = (seat, g) => {
  const me = g.players[seat], foes = g.players.filter((p, i) => i !== seat), far = (p) => Math.hypot(p.x - me.x, p.z - me.z)
  const t = g.it === seat ? foes.reduce((a, b) => (far(a) < far(b) ? a : b)) : g.players[g.it], s = g.it === seat ? 1 : -1; let x = (t.x - me.x) * s, z = (t.z - me.z) * s
  if (s < 0) { x -= me.x * 0.4; z -= me.z * 0.4 }
  if (inWall(me.x + Math.sign(x) * 0.6, me.z + Math.sign(z) * 0.6)) [x, z] = [z, -x]
  const l = Math.hypot(x, z) || 1; return pack({ x: x / l, z: z / l, a: s > 0 && far(t) < 1.1 && g.safe <= 0 })
}
const seeded = (a) => () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296 }
/** Đường truyền xấu: mỗi gói trễ `delay` bước, xê dịch `shake`, mất theo tỉ lệ `loss`. */
function createLine({ delay = 9, shake = 2, loss = 0.03, seed = 1 } = {}) {
  const random = seeded(seed), way = []; let now = 0
  return { cut: false, send(text, to) { if (!this.cut && random() >= loss) way.push({ at: now + Math.max(0, Math.round(delay + (random() * 2 - 1) * shake)), text, to }) }, step() { now++; for (let i = 0; i < way.length; i++) if (way[i].at <= now) { const [p] = way.splice(i--, 1); p.to(p.text) } } }
}
function table(seats, o = {}) {
  const line = createLine(o), game = createTag(), host = createHost({ game, bot }); game.seen = o.fair === false ? null : host.seen
  const guests = seats.map((seat) => { const g = createGuest({ game: createTag(), seat, send: (t) => line.send(t, (x) => host.receive(seat, x)) }); host.sit(seat, (t) => line.send(t, g.receive)); return { g, seat, on: true, seen: [] } })
  return { line, host, game, guests, step() { for (const x of guests) if (x.on) { x.g.step(bot(x.seat, x.g.game)); x.seen.push(...x.g.events.map((e) => ({ ...e }))) } host.step(); line.step() } }
}

test('lệnh đi qua mạng không đổi, rác bị bỏ', () => {
  for (let i = 0; i < 400; i++) { const c = { x: Math.sin(i * 0.7), z: Math.cos(i * 0.7), a: i % 2 > 0, b: i % 3 > 0 }, d = unpack(pack(c)); assert.ok(isCommand(pack(c)) && Math.hypot(c.x - d.x, c.z - d.z) < 0.004); assert.deepEqual([d.a, d.b], [c.a, c.b]); assert.equal(pack(d), pack(c)) }
  for (const bad of ['', '[]', '7', 'null', '{', 'x'.repeat(20000), undefined, new ArrayBuffer(4)]) assert.equal(read(bad), null)
})
test('keep và back giữ đủ: khôi phục rồi chạy tiếp vẫn y như cũ', () => {
  const a = createPlayer(-8, -8), b = createPlayer(0, 9), random = seeded(5); let c = 0
  for (let i = 0; i < 3000; i++) { if (random() < 0.03) c = pack({ x: Math.sin(random() * 6.3), z: Math.cos(random() * 6.3) }); if (i % 50 === 0) b.back(JSON.parse(JSON.stringify(a.keep()))); a.step(c); b.step(c); assert.deepEqual(b.keep(), a.keep(), `bước ${i}`) }
})
for (const [seed, seats] of [[1, [2]], [2, [1, 3]], [3, [1, 2, 3]]]) test(`trễ 150 ms mỗi chiều, mất 3% gói, khách ở ghế ${seats}`, () => {
  const t = table(seats, { seed }), truth = new Map(), told = []; let looks = 0, astray = 0, off = 0
  for (let i = 0; i < 60 * 90; i++) {
    t.step(); truth.set(t.host.tick, t.game.players.map((p) => p.keep())); told.push(...t.game.events.map((e) => ({ ...e })))
    for (const { g, seat } of t.guests) { if (Math.hypot(...g.off) > 0.3) off++; const was = truth.get(Math.floor(g.view)); if (was && g.view <= t.host.tick) g.game.players.forEach((p, k) => { if (k !== seat) { looks++; if (Math.hypot(p.x - was[k][0], p.z - was[k][2]) > 0.4) astray++ } }) }
  }
  t.guests.forEach((x) => { x.on = false }); const last = [...t.game.score]; for (let i = 0; i < 120; i++) { for (const { g, seen } of t.guests) { g.step(0); seen.push(...g.events.map((e) => ({ ...e }))) } t.line.step(); t.host.step() }
  assert.ok(told.length > 5, 'có chạm nhau'); assert.ok(astray / looks < 0.005, `người khác sai chỗ ${astray}/${looks}`); assert.ok(off / (5400 * seats.length) < 0.03, `bị kéo về ${off} lần`)
  for (const { seen } of t.guests) { const n = seen.map((e) => e.n); assert.equal(new Set(n).size, n.length, 'không báo hai lần'); assert.ok(told.every((e) => n.includes(e.n)), 'không sót') }
  assert.ok(last.reduce((a, b) => a + b) === told.length)
})
test('thấy trúng là trúng: xét theo hình người bấm đang nhìn', () => {
  const rate = (fair) => { let hit = 0, tries = 0; for (const seed of [11, 12, 13]) { const t = table([1, 2, 3], { seed, fair }); for (let i = 0; i < 5400; i++) t.step(); hit += t.game.score.slice(1).reduce((a, b) => a + b); tries += t.game.tries.slice(1).reduce((a, b) => a + b) } return hit / tries }
  const fair = rate(true), raw = rate(false); assert.ok(fair > 0.6 && fair > raw * 1.3, `có bù trễ ${fair.toFixed(2)}, không bù ${raw.toFixed(2)}`)
})
test('khách im lặng thì máy chơi thay, quay lại thì lấy lại chỗ', () => {
  const t = table([2], { seed: 6 }), [x] = t.guests; for (let i = 0; i < 300; i++) t.step(); x.on = false; for (let i = 0; i < NET.away + 60; i++) t.step(); assert.ok(t.host.away(2))
  x.on = true; for (let i = 0; i < 120; i++) t.step(); assert.ok(!t.host.away(2)); const a = x.g.game.players[2], b = t.game.players[2]; assert.ok(Math.hypot(a.x - b.x, a.z - b.z) < 4)
})
test('chủ phòng đẩy khách đi chỗ khác thì khách theo đúng, hình trượt chứ không giật', () => {
  const t = table([2], { seed: 8 }), g = t.guests[0].g; for (let i = 0; i < 120; i++) t.step()
  const p = t.game.players[2]; p.x += p.x > 0 ? -2 : 2; let jump = 0, was = null
  for (let i = 0; i < 90; i++) { t.step(); const at = g.game.players[2].x + g.off[0]; if (was !== null) jump = Math.max(jump, Math.abs(at - was)); was = at }
  const m = g.game.players[2]; assert.ok(g.fixed > 0 && Math.hypot(m.x - p.x, m.z - p.z) < 1.8, 'về đúng chỗ (chỉ sớm hơn quãng đường truyền)'); assert.ok(jump < 0.6, `hình nhảy ${jump.toFixed(2)} m`)
})
test('gói rác không làm hỏng trận, gửi dồn lệnh không chạy nhanh hơn', () => {
  const game = createTag(), h = createHost({ game, bot }); let sent; h.sit(2, (x) => { sent = JSON.parse(x) })
  for (const d of ['', '{}', 'null', '{"r":1}', '{"r":1,"n":0,"c":[]}', '{"r":1,"n":-4,"c":[1]}', '{"r":1,"n":0,"c":["x"]}', '{"r":1,"n":0,"c":[99999999]}', '{"r":1,"n":1e99,"c":[1]}', '{"r":2,"n":0,"c":[1]}', write({ r: 1, n: 0, c: Array(5000).fill(1) })]) { h.receive(2, d); h.receive(9, d); for (let i = 0; i < 3; i++) h.step() }
  assert.equal(sent.a, -1, 'không gói nào được nhận')
  for (const d of ['{"r":1,"n":0,"c":[33],"v":"x","e":1e9}', '{"r":1,"n":5,"c":[32768],"v":-1e300,"e":-3}']) { h.receive(2, d); for (let i = 0; i < 3; i++) h.step() }
  assert.equal(sent.a, 5, 'số lạ trong gói hợp lệ không làm hỏng gì')
  const run = (many) => { const game = createTag(), h = createHost({ game, bot }); h.sit(2, () => {}); game.players[2].back([-14, 0, -10, 0, 0, 0]); for (let i = 0; i < 240; i++) { h.receive(2, write({ r: 1, n: i * many, c: Array(many).fill(pack({ x: 1 })), v: i })); h.step() } return game.players[2].x + 14 }
  const honest = run(1), greedy = run(40); assert.ok(honest > 15 && greedy < honest * 1.1, `${honest.toFixed(1)} và ${greedy.toFixed(1)} m`)
  assert.ok(game.players.every((p) => Number.isFinite(p.x)))
})
```

Rồi thử thật, vì đường truyền giả không thay được: hai trang trên một máy; máy tính với điện thoại; hai trình duyệt khác nhau; **hai mạng khác nhau** (Wi-Fi và 4G). Với mỗi cặp: chơi hết trận, đấu lại, tải lại trang giữa trận, chủ phòng thoát, gõ sai mã.

## 5. Nghiệm thu

1. `tests/net.test.mjs` đạt với luật thật, không nới các mức.
2. Khách sửa mã để gửi vị trí, điểm, hay gửi dồn lệnh: không được lợi gì.
3. Mọi lỗi nối đều có câu tiếng Việt nói phải làm gì; không treo ở "đang nối".
4. Game chơi một mình vẫn chạy khi máy chủ ghép phòng hỏng.
5. Ghi rõ cặp mạng, trình duyệt nào **chưa thử**.
