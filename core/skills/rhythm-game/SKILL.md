---
name: rhythm-game
description: >-
  Làm game nhịp nhạc và nhảy theo nhạc trên web: dò tốc độ và phách từ file mp3 bất kỳ, đồng hồ lấy từ âm thanh nên không lệch, chấm Perfect/Great/Miss, tự xếp nốt, bù trễ tai nghe, mở mp3 của người chơi, nhân vật nhảy đúng phách, bot thử độ khó. Dùng khi làm game âm nhạc, game nhảy, hoặc cần hiệu ứng khớp nhịp bài hát.
---

# Game nhịp nhạc

Game nhịp hỏng vì **lệch giờ**, không phải vì thiếu hình. Làm theo thứ tự: đồng hồ, chấm điểm, nốt, bù trễ; có bot thử rồi mới làm hình. Vòng chơi và cổng từng mốc theo `web-game-gameplay`, phát nhạc theo `game-audio`.

## 1. Đồng hồ: chỉ tin âm thanh

```js
// file: song.js
/** Phát bài và cho biết đang ở giây nào của file, đúng theo TAI NGƯỜI NGHE. Giờ lấy từ đồng hồ âm thanh, không bao giờ từ Date, setInterval hay cộng dồn dt. */
export function createSong(ctx, buffer, out = ctx.destination) {
  let src = null, from = 0, startAt = 0, stopped = 0, last = -Infinity
  const song = {
    /** Người chơi chỉnh, giây; tai nghe Bluetooth trễ 0,1-0,3. */ offset: 0,
    get playing() { return !!src },
    play(at = 0, wait = 0.1) { song.stop(); src = ctx.createBufferSource(); src.buffer = buffer; src.connect(out); from = at; startAt = ctx.currentTime + wait; last = -Infinity; src.start(startAt, at) },
    stop() { if (!src) return; stopped = Math.max(0, from + ctx.currentTime - startAt); src.stop(); src.disconnect(); src = null },
    now() { if (!src) return stopped; const t = from + ctx.currentTime - startAt - (ctx.outputLatency || ctx.baseLatency || 0) - song.offset; return (last = Math.max(last, t)) },
    /** Giây lúc ngón tay chạm phím, không phải lúc khung hình tới lượt xử lý. */
    at(event) { return song.now() - Math.min(0.1, Math.max(0, (performance.now() - event.timeStamp) / 1000)) },
    /** Tạm dừng rồi chơi tiếp: lùi lại để người chơi kịp bắt nhịp. */
    pause() { song.stop() }, resume(back = 1.5) { song.play(Math.max(0, stopped - back), 0.3) },
  }
  return song
}
/** Trộn về một kênh cho `findBeat`. */
export function mono(buffer) { const x = buffer.getChannelData(0).slice(); for (let c = 1; c < buffer.numberOfChannels; c++) { const y = buffer.getChannelData(c); for (let i = 0; i < x.length; i++) x[i] += y[i] } return x.map((v) => v / buffer.numberOfChannels) }
```

- Vị trí nốt trên màn hình tính lại từ `song.now()` ở **mỗi khung hình**, không cộng dồn: `y = (note.t - song.now()) * speed`. Khung hình khựng thì nốt nhảy tới đúng chỗ, không trễ dần.
- Nhạc phát bằng `AudioBufferSourceNode`, không dùng thẻ `<audio>`: `audio.currentTime` nhảy bậc, lệch tới vài chục mili giây.
- Mỗi trình giải mã chèn một khoảng im riêng ở đầu file mp3. Giờ của nốt phải đo trên **buffer đã giải mã**, hoặc tính từ tiếng đầu tiên của bài.
- Đổi tab, mất tiêu điểm, có cuộc gọi: `pause()`. Chơi tiếp thì lùi 1,5 giây.
- Trình duyệt chỉ cho phát sau lần chạm đầu tiên: gọi `ctx.resume()` trong nút Bắt đầu.

## 2. Dò nhịp từ một bài bất kỳ

```js
// file: beat.js
// Dò nhịp của một bài có tốc độ đều. Chỉ nhận và trả số: không Web Audio, không DOM, nên chạy được trong Worker và `node --test`.
const HOP = 0.01 // mỗi giá trị của đường cong ứng với 10 ms

/** Độ mạnh của tiếng bắt đầu ở từng 10 ms: all = mọi tiếng, bass = riêng tiếng trầm, drum = tiếng tới rồi tắt trong 0,1 giây như trống. */
export function onsets(x, rate) {
  const hop = rate * HOP, n = Math.floor(x.length / hop), low = 1 - Math.exp((-2 * Math.PI * 150) / rate), mid = 1 - Math.exp((-2 * Math.PI * 2000) / rate)
  const loud = [0, 1, 2].map(() => new Float32Array(n)), level = [0, 1].map(() => new Float32Array(n)); let a = 0, b = 0, c = 0
  for (let i = 0; i < n; i++) {
    const from = Math.floor(i * hop), to = Math.floor((i + 1) * hop), e = [0, 0, 0]
    for (let k = from; k < to; k++) { const v = x[k]; a += (v - a) * low; b += (a - b) * low; c += (v - c) * mid; e[0] += b * b; e[1] += (c - b) ** 2; e[2] += (v - c) ** 2 }
    e.forEach((s, k) => { loud[k][i] = Math.log(1e-7 + s / (to - from)); if (k < 2) level[k][i] = Math.sqrt(s / (to - from)) })
  }
  const rise = loud.map((e) => {
    const up = new Float32Array(n), out = new Float32Array(n), R = 25; let sum = 0
    for (let i = 3; i < n; i++) up[i] = Math.max(0, (e[i] + e[i - 1] - e[i - 2] - e[i - 3]) / 2)
    for (let i = -R; i < n; i++) { if (i + R < n) sum += up[i + R]; if (i > R) sum -= up[i - R - 1]; if (i >= 0) out[i] = Math.max(0, up[i] - sum / (R * 2 + 1)) } // trừ mức chung quanh: đoạn to và đoạn nhỏ tính như nhau
    return out
  })
  const drum = new Float32Array(n)
  for (const l of level) {
    const d = new Float32Array(n); let sum = 0
    for (let i = 3; i < n - 11; i++) { const top = Math.max(l[i], l[i + 1], l[i + 2]); sum += d[i] = Math.max(0, Math.min(top - (l[i - 2] + l[i - 3]) / 2, top - (l[i + 9] + l[i + 10] + l[i + 11]) / 3)) }
    if (sum) for (let i = 0; i < n; i++) drum[i] += (d[i] * n) / sum
  }
  return { all: rise[0].map((v, i) => v + rise[1][i] * 0.8 + rise[2][i] * 0.7), bass: rise[0], drum }
}
const at = (o, t) => { const i = t / HOP, k = Math.floor(i), f = i - k; return (o[k] ?? 0) * (1 - f) + (o[k + 1] ?? 0) * f }
const near = (o, t) => { const i = Math.round(t / HOP); return Math.max(o[i - 1] ?? 0, o[i] ?? 0, o[i + 1] ?? 0) }
const mean = (o, gap, phase, read = at) => { let s = 0, n = 0; for (let t = phase; t < o.length * HOP; t += gap, n++) s += read(o, t); return s / Math.max(1, n) }

/** Tốc độ thô: đường cong giống chính nó sau một, hai, bốn phách; hơi ưu tiên tốc độ hay gặp quanh 116. */
function roughTempo(o, lo, hi) {
  const avg = o.reduce((s, v) => s + v, 0) / o.length, y = o.map((v) => v - avg), first = Math.floor(60 / hi / HOP) - 1, last = Math.ceil((60 / lo / HOP) * 4) + 2, same = new Float32Array(last + 1)
  for (let l = first; l <= last; l++) { let s = 0; for (let i = l; i < y.length; i++) s += y[i] * y[i - l]; same[l] = s / Math.max(1, y.length - l) }
  let best = [lo, -Infinity]
  for (let bpm = lo; bpm <= hi; bpm += 0.25) { const g = 60 / bpm, s = (at(same, g) + at(same, g * 2) + at(same, g * 4) * 0.8) * Math.exp(-0.5 * (Math.log2(bpm / 116) / 0.75) ** 2); if (s > best[1]) best = [bpm, s] }
  return best[0]
}

/** x: mẫu âm một kênh. Trả { bpm, first: giây của phách đầu một ô nhịp, clear: phách rõ tới đâu }, hoặc null khi bài dưới 8 giây hay im lặng. clear dưới 1,6: đừng tin. */
export function findBeat(x, rate, { lo = 84, hi = 168 } = {}) {
  if (x.length < rate * 8) return null
  const { all, bass, drum } = onsets(x, rate); if (!all.some((v) => v > 0.05)) return null
  let best = { s: -1 }; const scan = (bpm, step) => { for (let p = 0; p < 60 / bpm; p += step) { const s = mean(all, 60 / bpm, p); if (s > best.s) best = { s, bpm, p } } }
  const rough = roughTempo(all, lo, hi); for (let b = rough - 1.5; b <= rough + 1.5; b += 0.05) scan(b, 0.01)
  for (const w of [0.05, 0.012]) { const c = best.bpm; for (let b = c - w; b <= c + w; b += w / 6) scan(b, 0.004) }
  const fine = best, whole = Math.round(fine.bpm) // phần mềm làm nhạc hầu như luôn đặt số nguyên
  if (Math.abs(fine.bpm - whole) < 0.06) { best = { s: -1 }; scan(whole, 0.002); if (best.s < fine.s * 0.97) best = fine }
  const gap = 60 / best.bpm, avg = all.reduce((s, v) => s + v, 0) / all.length, clear = best.s / Math.max(1e-6, (mean(all, gap, best.p + gap / 2) + avg) / 2)
  const half = (best.p + gap / 2) % gap; if (mean(drum, gap, half, near) > mean(drum, gap, best.p, near) * 1.08) best.p = half // hi-hat và bass hay chơi giữa hai phách: phách thật là chỗ trống đánh mạnh hơn
  let first = best.p, top = -1; for (let k = 0; k < 4; k++) { const s = mean(bass, gap * 4, best.p + k * gap, near); if (s > top * 1.03) { top = s; first = best.p + k * gap } } // phách nhiều tiếng trầm nhất mở đầu ô nhịp
  return { bpm: best.bpm, first: Math.max(0, first - 0.008), clear }
}
```

```js
const buffer = await ctx.decodeAudioData(await file.arrayBuffer())
const beat = findBeat(mono(buffer), buffer.sampleRate) // khoảng 0,1-0,3 giây cho bài 2 phút; bài dài thì chạy trong Worker
if (!beat || beat.clear < 1.6) say('Bài này nhịp không rõ, có thể nhảy lệch')
```

Đo trên 20 bài pop có lời, 95-140 BPM: đúng tốc độ cả 20, 1 bài rơi vào giữa hai phách. Bài tự tạo trên 150 BPM có tiếng trầm dày giữa hai phách thì có thể ra 2/3 tốc độ. Không dùng được cho nhạc thu trực tiếp có tốc độ trôi. Vì vậy **luôn có hai nút sửa tay**, nhớ theo từng bài: "Dời nửa phách" (`first += 30 / bpm`) và "Nhịp khác" (dò lại với `lo`, `hi` khác). Bài đi kèm game thì dò một lần, ghi `bpm`, `first` vào dữ liệu và nhờ người nghe kiểm.

## 3. Nốt và chấm điểm

```js
// file: rhythm.js
// Luật game nhịp: thuần số, không đồng hồ, không DOM. Bên ngoài đưa giây của bài hát vào.
export const WINDOWS = [{ id: 'perfect', late: 0.045, points: 100 }, { id: 'great', late: 0.09, points: 80 }, { id: 'good', late: 0.14, points: 50 }] // giây lệch tối đa
const WORST = WINDOWS.at(-1).late
const random = (seed) => () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296 }

/** Xếp nốt cho một bài. level 1: hai phách một nốt, 2: mỗi phách, 3: thêm nửa phách ở chỗ nhạc mạnh (`strength(giây)` từ `onsets`). Cùng seed ra cùng một bài. */
export function makeChart({ bpm, first, length, level = 1, lanes = 4, seed = 1, strength = () => 0 }) {
  const beat = 60 / bpm, rnd = random(seed), notes = []; let last = -1, same = 0
  const from = first + 8 * beat, to = length - 4 * beat, half = [] // 8 phách đầu để người chơi bắt nhịp
  for (let i = 0; from + (i + 0.5) * beat < to; i++) half.push(strength(from + (i + 0.5) * beat))
  const loud = [...half].sort((a, b) => b - a)[Math.floor(half.length * 0.3)] ?? Infinity
  for (let i = 0; from + i * beat < to; i++) for (const extra of [0, 0.5]) {
    if (extra ? level < 3 || !(half[i] > 0 && half[i] >= loud) : level === 1 && i % 2) continue
    let lane = Math.floor(rnd() * lanes); if (lane === last && same >= 1) lane = (lane + 1 + Math.floor(rnd() * (lanes - 1))) % lanes // không quá hai lần liền một phím
    same = lane === last ? same + 1 : 0; last = lane; notes.push({ t: from + (i + extra) * beat, lane })
  }
  return notes
}

/** Một lượt chơi. `tick(t)` mỗi khung hình, `press(lane, t)` khi bấm; cả hai trả danh sách { note, id, late }. */
export function createRound(notes) {
  const left = notes.map((n, i) => ({ ...n, i })), count = { perfect: 0, great: 0, good: 0, miss: 0 }, lates = []
  let points = 0, combo = 0, best = 0, now = -Infinity
  const judge = (n, late) => {
    const w = late === null ? null : WINDOWS.find((x) => Math.abs(late) <= x.late), id = w?.id ?? 'miss'
    left.splice(left.indexOf(n), 1); count[id]++; combo = w ? combo + 1 : 0; best = Math.max(best, combo); if (w) { points += w.points; lates.push(late) }
    return { note: n, id, late }
  }
  const round = {
    count, get combo() { return combo }, get best() { return best }, get over() { return !left.length },
    get score() { return notes.length ? points / (notes.length * 100) : 0 }, // 0..1 trên cả bài
    /** Người chơi thường bấm lệch bao nhiêu giây (dương là muộn): dùng để gợi ý chỉnh trễ. */
    get usualLate() { return lates.length < 8 ? null : [...lates].sort((a, b) => a - b)[lates.length >> 1] },
    tick(t) { const out = []; now = Math.max(now, t); while (left.length && now > left[0].t + WORST) out.push(judge(left[0], null)); return out }, // giờ không chạy lùi nên không chấm hai lần
    press(lane, t) { const out = round.tick(t), n = left.find((x) => x.lane === lane && Math.abs(t - x.t) <= WORST); if (n) out.push(judge(n, t - n.t)); return out }, // bấm lúc không có nốt: không phạt
  }
  return round
}
/** Người chơi giả để thử độ khó: lệch tối đa `jitter` giây, hoặc bấm loạn. */
export function playRound(notes, { jitter = 0.05, mash = false, seed = 7, lanes = 4 } = {}) {
  const round = createRound(notes), rnd = random(seed), end = notes.at(-1).t + 1
  if (mash) for (let t = 0; t < end; t += 0.1) round.press(Math.floor(rnd() * lanes), t)
  else for (const [t, lane] of notes.map((n) => [n.t + (rnd() * 2 - 1) * jitter, n.lane]).sort((a, b) => a[0] - b[0])) round.press(lane, t)
  round.tick(end); return round
}
```

```js
const curve = onsets(samples, rate).all
const notes = makeChart({ ...beat, length: buffer.duration, level: 2, seed: 1, strength: (t) => curve[Math.round(t * 100)] ?? 0 })
const round = createRound(notes)
addEventListener('keydown', (e) => { if (e.repeat) return; const lane = 'dfjk'.indexOf(e.key); if (lane >= 0) show(round.press(lane, song.at(e))) })
// mỗi khung hình: show(round.tick(song.now()))
```

- Cảm ứng nghe `pointerdown`, không nghe `click`: `click` tới khi nhấc tay. Đặt `touch-action: none` cho vùng bấm.
- Khung chấm 45 / 90 / 140 mili giây là vừa tay cho người chơi thường. Khắt khe hơn thì phần lớn điểm mất vì trễ của máy chứ không vì tay.
- Chấm xong hiện ngay chữ và "hơi sớm" hoặc "hơi muộn"; tiếng bấm phát sau, không dùng để chấm.
- **Kiểu nhảy theo chuỗi** (bấm đúng dãy mũi tên rồi bấm phím chốt đúng phách cuối): mỗi lượt 8 phách, mũi tên hiện 4-7 phách trước phách chốt, số mũi tên bằng số cấp. Chỉ phím chốt được chấm theo giờ. Trượt thì nghỉ một lượt, nhân vật về dáng chờ.
- Cân bằng bằng máy trước khi cho người thử: `playRound(notes, { jitter: 0.05 })` phải trên 0,9; `0.1` khoảng 0,8; `0.2` khoảng nửa; `{ mash: true }` phải thua. Ngưỡng qua bài khoảng 0,5-0,6.

## 4. Bù trễ

- `outputLatency` không biết hết độ trễ của tai nghe Bluetooth (0,1-0,3 giây). Có thanh "Lệch tiếng" từ -200 tới 300 mili giây, gán vào `song.offset`, lưu lại.
- Tự gợi ý: hết bài mà `round.usualLate` lớn hơn 0,025 thì hiện "Bạn thường bấm muộn 40 ms, chỉnh cho khớp?" và cộng số đó vào `song.offset` khi họ đồng ý.
- Chỉ bù cho **giờ chấm và hình**, không dời nhạc.

## 5. Mp3 của người chơi

- Mở bằng `<input type="file" accept="audio/*" multiple>`, đọc ngay trên máy. **Không gửi đi đâu**, và nói rõ điều đó trên trang.
- Nhớ cho lần sau bằng IndexedDB (cất nguyên file cùng `bpm`, `first`); giới hạn khoảng 40 bài và có nút xóa. Không dùng localStorage: chỉ khoảng 5 MB.
- File hỏng, dưới 20 giây hoặc trên 30 MB: báo rõ và giữ bài đang có.
- Độ to mỗi bài một khác: đo RMS rồi chỉnh gain cho các bài bằng nhau, tối đa khoảng 1,7 lần.

**Nhạc đi kèm game:** chỉ dùng nhạc có giấy phép cho dùng trong game (CC0, CC BY kèm tên tác giả), ghi vào `ASSETS_LICENSE.md` và CREDITS. Nhạc nổi tiếng, bản cover, bản remix đều có chủ: đừng kèm theo, để người chơi tự mở file của họ.

## 6. Nhân vật nhảy đúng phách

- Đặt giờ của hoạt ảnh theo bài, không để tự chạy: `action.time = (Math.max(0, song.now() - beat.first) / beatLength / clipBeats % 1) * clip.duration; mixer.update(0)`. `clipBeats` là số phách mà động tác kéo dài (thường 4 hoặc 8).
- Bước chạm sàn phải rơi vào phách. Lệch cố định thì cộng một độ lệch riêng cho động tác đó, đo một lần.
- Ghép 12-20 động tác 8 phách; mỗi bài một thứ tự riêng theo hạt giống, có bản soi gương. Một bài nhảy cố định cho mọi bài hát trông giả ngay.
- Chuyển động tác ở đầu ô nhịp, trộn 0,2-0,3 giây. Trong lúc nạp bài hoặc chờ lượt: dáng chờ nhún nhẹ, một vòng 4 phách, vai lệch 2-5 cm; nhún sâu hơn trông như say.
- Nguồn động tác và máy đo khớp: `character-animation`. Váy, áo dài khi nhảy: `character-outfits`.
- Sáu người nhảy cùng lúc thì tự hạ độ nét khi máy chậm: hai đoạn 45 khung liền trên 24 mili giây thì giảm `setPixelRatio` còn 0,8 rồi 0,62, không tăng lại giữa bài để hình khỏi nhấp nháy.
- Đèn chớp theo nhịp dưới 3 lần một giây và có nút "Giảm chớp sáng"; tôn trọng `prefers-reduced-motion`.

## 7. Nghiệm thu

1. Test chạy bằng `node --test`: cùng hạt giống ra cùng nốt, bấm trùng không chấm hai lần, bỏ nốt thì Miss, bốn mức tay nghề của bot ra điểm đúng thứ tự.
2. Test dò nhịp với âm tự tạo đã biết đáp án (tiếng "bụp" mỗi 0,5 giây là 120 BPM).
3. Tạm dừng, đổi tab, chơi tiếp: nốt vẫn khớp nhạc.
4. **AI không nghe được.** Nhờ người dùng nghe từng bài xem tiếng gõ có rơi vào trống không, và chơi thử trên điện thoại thật.
