---
name: game-bots
description: >-
  Máy chơi thay người và cân bằng luật bằng số đo: đối thủ và đồng đội bấm đúng nút như người, ba mức khó không gian lận, máy tự đấu hàng trăm trận để chọn thông số, biết khi nào chênh lệch là thật hay do may rủi. Dùng khi làm AI đối thủ, bot, mức khó, hoặc khi luật mất cân bằng.
---

# Máy chơi và cân bằng luật

Hai việc dùng chung một máy chơi: làm đối thủ cho người, và tự đấu để biết luật có công bằng không. Cần luật chạy được trong Node, không có hình (`web-game-gameplay` mục 2). Bot đi hết màn, bot đánh trùm: mục 4 của skill đó.

## 1. Máy chơi không gian lận

- Trả về **đúng lệnh mà người bấm** (`{ x, z, a, b }`). Không sửa vị trí, tốc độ, điểm; không chạy nhanh hơn, không với xa hơn.
- Mức khó chỉnh bằng **suy nghĩ thưa, tay chậm, bấm hụt, bỏ lỡ cơ hội**, không bằng máu hay tốc độ. Nếu vẫn muốn cho máy lợi thế thì nói rõ với người chơi.
- Mọi ngẫu nhiên lấy từ hàm có hạt giống, để trận hay lỗi lặp lại được.
- Khoảng cách tính theo **giây để tới nơi**, không theo mét: leo mái, vòng qua tường đều tốn giờ.
- Đuổi thì nhắm chỗ đối thủ **sắp tới**; hai máy cùng đội thì một đuổi, một chặn đường về, không cùng chạy tới một điểm.
- Đồng đội máy phải biết chạy chỗ đón bóng và chuyền cho người.

```js
// file: src/core/bot.js
/** think: giây giữa hai lần quyết định. late: giây tay chậm hơn mắt. miss: tỉ lệ bấm hụt. sharp 0..1: thấy được cơ hội tới đâu. */
export const LEVELS = {
  easy: { think: 0.38, late: 0.18, miss: 0.18, sharp: 0.45 },
  normal: { think: 0.3, late: 0.14, miss: 0.12, sharp: 0.6 },
  hard: { think: 0.24, late: 0.1, miss: 0.07, sharp: 0.74 },
}
/**
 * Khung của một máy chơi. decide(game, seat, S, random) trả { x, z } là chỗ muốn tới, có thể kèm a, b là nút muốn bấm.
 * Trả về bot(game) -> { x, z, a, b }: đúng lệnh mà người chơi gửi. Máy không được sửa vị trí, tốc độ hay điểm.
 */
export function createBot({ seat, level = 'normal', random, decide }) {
  const S = typeof level === 'string' ? LEVELS[level] : level, line = []
  let next = random() * S.think, goal = null, still = 0, mark = null, aside = 0, turn = 0
  return (game) => {
    const me = game.players[seat], out = { x: 0, z: 0, a: false, b: false }
    if ((next -= 1 / 60) <= 0) { // suy nghĩ thưa và không đều, như người
      next = S.think * (0.7 + random() * 0.6); goal = decide(game, seat, S, random)
      for (const k of ['a', 'b']) if (goal?.[k] && random() >= S.miss) line.push({ k, t: S.late * (0.6 + random() * 0.8) })
    }
    for (const q of line) if ((q.t -= 1 / 60) <= 0) out[q.k] = true
    for (let i = line.length; i--;) if (line[i].t <= 0) line.splice(i, 1)
    if (!goal) return out
    const dx = goal.x - me.x, dz = goal.z - me.z, l = Math.hypot(dx, dz)
    if (l > 0.15) { out.x = dx / l; out.z = dz / l }
    if ((still += 1 / 60) > 1.2) { // hơn một giây mà không nhúc nhích: bước sang bên rồi nghĩ lại
      if (l > 1 && mark && Math.hypot(me.x - mark.x, me.z - mark.z) < 0.7) { aside = 0.45; turn = random() < 0.5 ? 1.7 : -1.7; next = 0 }
      still = 0; mark = { x: me.x, z: me.z }
    }
    if ((aside -= 1 / 60) > 0) { const c = Math.cos(turn), s = Math.sin(turn); [out.x, out.z] = [out.x * c - out.z * s, out.x * s + out.z * c] }
    return out
  }
}
```

## 2. Máy tự đấu

```js
// file: tools/simulate.mjs
// Máy tự đấu hàng trăm trận trên mọi nhân CPU trừ một, in bảng để chọn thông số.
//   node tools/simulate.mjs [số trận mỗi dòng] [tên bộ trong ROWS]
import os from 'node:os'
import { Worker, isMainThread, parentPort } from 'node:worker_threads'
import { fileURLToPath } from 'node:url'
import { ROWS, playMatch } from './match.mjs'

/** Khoảng tin cậy 95% của tỉ lệ (Wilson): 200 trận thắng 53% nghĩa là 46–60%, chưa nói lên gì. */
export function range(wins, n) {
  if (!n) return [0, 1]
  const z = 1.96, p = wins / n, d = 1 + (z * z) / n, mid = (p + (z * z) / (2 * n)) / d, half = (z * Math.sqrt((p * (1 - p)) / n + (z * z) / (4 * n * n))) / d
  return [Math.max(0, mid - half), Math.min(1, mid + half)]
}
function sum(rows) {
  const n = rows.length, decided = rows.filter((r) => r.winner >= 0), won = decided.filter((r) => r.winner === 0).length, out = { matches: n, draws: n - decided.length, win: won / (decided.length || 1), range: range(won, decided.length), side: decided.filter((r) => r.side === 0).length / (decided.length || 1), sideRange: range(decided.filter((r) => r.side === 0).length, decided.length) }
  for (const k of Object.keys(rows[0].stats)) out[k] = rows.reduce((s, r) => s + r.stats[k], 0) / n
  return out
}
/** rows: [tên, thông số thay đổi, [bot đội 0, bot đội 1]]. Trận lẻ đổi sân, để lợi thế của một bên sân không lẫn vào kết quả. */
export async function runRows(rows, matches) {
  const jobs = rows.flatMap(([, changes, teams = [{}, {}]], row) => Array.from({ length: matches }, (_, i) => ({ row, swap: i % 2 === 1, seed: i + 1, changes, teams: i % 2 ? [teams[1], teams[0]] : teams })))
  const found = rows.map(() => []), file = fileURLToPath(import.meta.url), size = Math.max(1, Math.min(os.availableParallelism() - 1, jobs.length))
  let next = 0
  await Promise.all(Array.from({ length: size }, () => new Promise((ok, no) => {
    const w = new Worker(file), send = () => { if (next >= jobs.length) { ok(); return w.terminate() } w.postMessage(jobs.slice(next, next += 8)) }
    w.on('message', (list) => { for (const { row, swap, r } of list) found[row].push({ ...r, side: r.winner, winner: swap && r.winner >= 0 ? 1 - r.winner : r.winner }); send() }); w.on('error', no); send()
  })))
  return found.map(sum)
}

if (!isMainThread) parentPort.on('message', (list) => parentPort.postMessage(list.map((j) => ({ row: j.row, swap: j.swap, r: playMatch(j) }))))
else if (process.argv[1] && fileURLToPath(import.meta.url).toLowerCase() === process.argv[1].toLowerCase()) {
  const matches = Number(process.argv[2]) || 200, rows = ROWS[process.argv[3] ?? Object.keys(ROWS)[0]], t0 = performance.now(), p = (x) => Math.round(x * 100) + '%', span = ([a, b]) => `${p(a)}–${p(b)}`
  if (!rows) { console.error('Có các bộ: ' + Object.keys(ROWS).join(', ')); process.exit(1) }
  const out = await runRows(rows, matches), extra = Object.keys(out[0]).slice(6)
  console.log(`| Thử | Đội 1 thắng (95%) | Bên sân trái thắng (95%) | Hòa | ${extra.join(' | ')} |\n|${'---|'.repeat(4 + extra.length)}`)
  out.forEach((s, i) => console.log(`| ${rows[i][0]} | ${p(s.win)} (${span(s.range)}) | ${p(s.side)} (${span(s.sideRange)}) | ${s.draws} | ${extra.map((k) => s[k].toFixed(1)).join(' | ')} |`))
  console.log(`\n${matches} trận mỗi dòng, ${((performance.now() - t0) / 1000).toFixed(0)} giây. Hai dòng có khoảng 95% chồng lên nhau thì chưa kết luận được: tăng số trận.`)
}
```

`tools/match.mjs` là phần riêng của mỗi game, xuất hai thứ:

```js
/** Một trận trọn vẹn không có hình; cùng seed thì cùng kết quả. winner: 0, 1, hoặc -1 khi hòa. Luôn có giới hạn giờ. */
export function playMatch({ seed, changes = {}, teams = [{}, {}] }) {
  const game = createGame({ ...TUNING, ...changes }), bots = teams.map((o, seat) => createBot({ seat, decide, random: createRandom(seed * 7919 + seat), ...o }))
  while (!game.over) game.step(bots.map((b) => b(game)))
  return { winner, stats: { 'giây/trận': game.time, 'chạm đầu tiên (giây)': first, 'điểm/trận': points, kẹt: stuck } }
}
export const ROWS = {
  levels: [['Vừa gặp vừa', {}], ['Khó gặp vừa', {}, [{ level: 'hard' }, {}]], ['Vừa gặp dễ', {}, [{}, { level: 'easy' }]]],
  numbers: [['Như hiện tại', {}], ['Choáng 0,5 giây', { stun: 0.5 }], ['Choáng 1,6 giây', { stun: 1.6 }]], // mỗi dòng đổi MỘT số
}
```

Đọc bảng:

- **200 trận thắng 53% nghĩa là 46–60%**: chưa nói lên gì. Muốn thấy chênh lệch 5% phải chạy từ 1.500 trận.
- Đổi một số mỗi dòng. Đổi hai số cùng lúc thì không biết số nào có tác dụng.
- Hai đội như nhau thì xem cột **bên sân**, không phải cột đội.
- Bộ thử có hạt giống cố định thì không lúc đạt lúc trượt; nhưng chỉnh mãi cho đạt đúng bộ đó là tự lừa mình: lần cuối chạy bằng hạt giống khác.

## 3. Cổng cân bằng (gợi ý, chỉnh theo game)

| Đo | Phải đạt |
|---|---|
| Hai bên cùng mức, theo bên sân | 45–55% |
| Mức trên gặp mức dưới liền kề | thắng 60–85%. Gần 100% là cách nhau quá xa |
| Lần chạm, trúng đầu tiên (5% sớm nhất) | sau ít nhất 5 giây |
| Trận kết thúc vì đủ điểm, không phải hết giờ | từ 60% |
| Mỗi đường đi, vũ khí, chiến thuật chính | được dùng trong ít nhất 20% số điểm |
| Bot bỏ hẳn một kỹ năng (không chuyền, chỉ bấm liên tục) | thua đa số |
| Đứng im quá 6 giây | 0 lần |

Sai số nào thì hỏi vì sao trước khi chỉnh. Ví dụ thật: đội biết chuyền thua 80%, vì đối thủ chộp ngay khi bóng rời tay; sửa **luật** (chỉ bắt được khi bóng rơi xuống) thì thắng 77%, còn chỉnh tầm ném thì không giúp gì. Bị giành giật liên tục giữa sân: cho người vừa cầm bóng một giây không ai chạm được, lần chạm mỗi bàn giảm từ 17 còn 6.

Sự kiện giữa trận (mưa, đường bị chặn): chạy cả hai bộ, có và không có sự kiện. Tỉ lệ thắng không được lệch, bot không được kẹt, và đường đi phải **thật sự đổi**; không đổi thì sự kiện chỉ là trang trí.

## 4. Nghiệm thu

1. Bảng mô phỏng có số trận và khoảng 95%, ghi vào tài liệu cùng thông số đã chọn.
2. Test giữ các mức ở mục 3 chạy trong `npm test`, dưới 30 giây.
3. Máy đấu máy chỉ nói luật **công bằng**, không nói game **vui**. Người thật chơi 5 trận ở mức Vừa rồi mới chốt.
