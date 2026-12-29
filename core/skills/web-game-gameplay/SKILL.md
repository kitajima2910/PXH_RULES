---
name: web-game-gameplay
description: >-
  Làm game chạy trên trình duyệt từ bản thử tới phát hành: vòng lặp bước cố định, luật chơi tách khỏi hình, bot tự chơi để kiểm thử, camera, cảm ứng và tay cầm, tự chỉnh đồ họa theo máy, cổng nghiệm thu từng mốc. Dùng khi làm hoặc sửa gameplay của game web 3D/2D.
---

# Gameplay cho game web

Hình ảnh theo `threejs-game-artist`, model theo `free-3d-assets`, hiệu ứng theo `stylized-vfx`, âm thanh theo `game-audio`. Đối thủ máy và cân bằng luật: `game-bots`; chơi chung qua mạng: `multiplayer-rooms`; hoạt ảnh nhân vật: `character-animation`. Game giải đố đọc thêm `puzzle-levels`; cài được và chơi khi mất mạng: `offline-pwa`; lên Microsoft Store: `microsoft-store`; trailer: `game-video`. Skill này lo phần chơi được, đã tay và ổn định.

## 1. Thứ tự làm

**Hai chặng.** Game mới dừng sau mốc 1 cho người dùng chơi thử; họ trả lời `làm tiếp phần hình và tiếng` thì mới sang mốc 2. Họ bảo "làm luôn" thì không dừng, nhưng vẫn làm khối xám chơi được trước.

Trước khi viết code, ghi `GAME_BRIEF.md` ở gốc project. Hỏi một lần, tối đa 4 câu, chỉ hỏi điều đề chưa nói:

```md
- Ý tưởng: dắt vịt qua đường, càng đi càng đông xe
- Nền tảng: web, chơi được trên điện thoại
- Điều khiển: vuốt hoặc phím mũi tên
- Số người chơi: 1
- Vòng chơi: qua đường → nhặt thóc → mở vịt mới → đường khó hơn
- Thắng khi: đưa đủ 5 vịt về hồ
- Thua khi: bị xe đụng 3 lần
- Phong cách hình: hoạt hình 3D, nắng chiều (AI chọn)
- Chặng: khối xám
```

**Để engine chơi thử** (`pxh engine shot vong-choi`): game khai báo màn hình đang ở đâu, và có bot tự bấm phím.

```js
// file: flow.js
const states = ['mo-dau', 'choi', 'thang', 'thua']
/** Gọi mỗi khi đổi màn hình. */
export function setScreen(name) {
  if (!states.includes(name)) throw Error('màn hình lạ: ' + name)
  document.documentElement.dataset.game = name
}
/** 'thang', 'thua' hoặc null: ván này để bot chơi. Bot trả về cùng loại lệnh với bàn phím, không sửa điểm hay máu. */
export const botGoal = () => new URLSearchParams(location.search).get('bot')
```

Bot bắt đầu sau khi bấm nút chơi như người thật, xong trong 30 giây. Trò chơi mãi không có thắng thì ghi `Thắng khi: không có`.

**Luật thắng thua phải có test mang đúng câu trong `GAME_BRIEF.md`** (check `game_rules`), gọi luật thật và thử mọi trường hợp câu đó nêu:

```js
test('Thua khi: bị xe đụng 3 lần', () => {
  const g = newGame()
  hit(g); hit(g); assert.equal(g.result, null) // chưa đủ thì chưa thua
  hit(g); assert.equal(g.result, 'thua')
})
```

**Mỗi lượt sửa chỉ 3 chỗ quan trọng nhất**, xong chụp hoặc chơi lại rồi mới chọn 3 chỗ tiếp. Danh sách dài hơn thì ghi lại, không làm hết một lượt.

**Phần hình đi theo ảnh chuẩn `GAME_REFERENCE.png`** ở gốc project: ảnh mẫu người dùng đưa, hoặc ảnh chụp game mà họ đã ưng. Làm đẹp một góc cảnh trước, chụp bằng `pxh engine shot hien-tai`, so với ảnh chuẩn theo thứ tự: ánh sáng và bóng, sương mù và chiều sâu, bảng màu, chất liệu, rồi mới tới chi tiết. Đạt rồi mới áp dụng cho cả game.

Mỗi mốc có **cổng**; chưa đạt thì chưa sang mốc sau. Cảm giác chơi phải do người thật duyệt, test không đo được.

| Mốc | Cổng |
|---|---|
| 1. Khối xám: mở đầu, đi, đánh, thua, thắng, chơi lại | `pxh engine shot vong-choi` đạt; người chơi 10 phút thấy đã tay |
| 2. Phong cách hình: đưa ra 2–3 bản cùng một cảnh để chọn | Người dùng chọn; đạt ngân sách khung hình |
| 3. Nhân vật và hoạt ảnh thật | Đánh vẫn đã tay như khối xám; vũ khí tới đích đúng lúc luật tính trúng |
| 4. Trọn màn chơi | Bot đi hết nhiều lần liên tiếp, không kẹt |
| 5. Âm thanh, menu, cài đặt | Tắt tiếng vẫn hiểu; menu dùng được bằng phím |
| 6. Ổn định rồi phát hành | Mục 7 |

**Tuyệt đối không dùng low-poly.** Khối xám chỉ để thử luật ở mốc 1; từ mốc 2, mọi bản hình đưa ra để chọn đều không được là low-poly, và tới mốc 4 không còn khối xám nào.

Không làm đồ họa trước khi mốc 1 đạt: luật chơi dở thì hình đẹp không cứu được. Ý tưởng mới ghi vào danh sách "sau bản 1.0".

## 2. Tách luật khỏi hình

```text
src/core/    luật, AI, va chạm, camera, input: JavaScript thuần, KHÔNG import three hay DOM
src/render/  chỉ đọc trạng thái và vẽ
src/story/   lời thoại, các đợt địch: dữ liệu, sửa không đụng luật
tests/       chạy src/core bằng `node --test`, không cần trình duyệt
```

Luật chạy theo bước cố định, để khung thời gian đỡ đòn hay né giống nhau ở máy 30, 60 và 144 FPS.

```js
// file: clock.js
export const STEP = 1 / 60
const MAX_STEPS = 5 // đứng hình lâu thì bỏ bớt thời gian, không tua nhanh trận đấu

/** Trả về advance(dt): gọi update(STEP) đủ số lần, trả hệ số 0..1 để nội suy hình giữa hai bước. */
export function createClock(update) {
  let acc = 0
  return (dt) => {
    acc = Math.min(acc + Math.max(0, dt), MAX_STEPS * STEP)
    while (acc >= STEP - 1e-9) { update(STEP); acc = Math.max(0, acc - STEP) }
    return acc / STEP
  }
}
```

- Luật quyết định lúc nào trúng đòn; hoạt ảnh chạy theo luật, không ngược lại.
- Mọi số chỉnh được gom vào một file; bản dev có bảng kéo thông số ngay khi đang chơi.
- Số ngẫu nhiên có hạt giống, để lỗi lặp lại được.
- Ghi lại các lệnh đã bấm là đủ để chạy lại y hệt: dùng cho bóng của lần chạy nhanh nhất, xem lại trận, và gửi lỗi.

## 3. Đánh có đã tay không

- Mỗi đòn đủ ba pha: lấy đà, trúng, thu đòn. Nhớ lệnh bấm sớm khoảng 150 ms.
- Đòn của địch báo trước rõ; tối đa 1–2 tên ra đòn cùng lúc, và hai đòn không chạm cùng một lúc.
- Bấm đỡ sớm hay muộn có tín hiệu khác nhau, để người chơi biết mà sửa.
- Trúng đòn: khựng hình vài chục mili giây, rung nhẹ, tia lửa, tiếng. Có cài đặt tắt rung và tắt nháy.
- Thua thì chơi lại ngay từ điểm lưu gần nhất; thua nhiều lần thì giảm nhẹ độ gắt.

## 4. Bot tự chơi là bộ test chính

Bot bấm **đúng phím của người chơi** qua cùng lớp input, có `jitter` là độ lệch tay tính bằng giây. Chạy vài chục trận với hạt giống khác nhau và đòi cả hai chiều:

| Bot | Phải |
|---|---|
| Đỡ khá (lệch 0,08 giây) | thắng ít nhất 90% |
| Đỡ vụng (lệch 0,2 giây) | vẫn thắng đa số |
| Chỉ bấm chém liên tục, hoặc chỉ một loại đòn | **thua** đa số |
| Đi hết màn | 20 lần liên tiếp không kẹt, không rơi |

Dòng thứ ba hay bị quên: bản đầu của nhiều game đánh nhau thắng được chỉ bằng cách bấm liên tục. Bot với `jitter: 0` là máy, không nói lên gì về người thật.

Lỗi đi xuyên vật: cho nhân vật chạy nhảy ngẫu nhiên hàng trăm nghìn bước rồi so vị trí với mọi mặt đã vẽ. Chân lún: đo đỉnh thấp nhất của giày so với mặt đất, cho mọi nhân vật và mọi loại mặt nền.

## 5. Camera và điều khiển

- Camera sau lưng: bị tường ép thì nâng lên nhìn từ trên, không lao vào đầu nhân vật; vào nhanh, ra chậm. Test quét nhiều chỗ đứng và hướng nhìn. Có khóa mục tiêu.
- Lớp input gộp phím, chuột, tay cầm và cảm ứng thành **một lệnh cho mỗi bước luật**. Đi chéo không nhanh hơn. Mất focus, đổi cảnh hoặc rút tay cầm thì nhả hết nút, nếu không nhân vật tự chạy mãi.
- **Tha thứ cho tay người:** vẫn nhảy được trong 0,1 giây sau khi bước hụt khỏi mép; bấm sớm 0,15 giây trước khi chạm đất vẫn được nhớ. Thiếu hai điều này, người chơi nói "phím không ăn".
- Càng ít nút càng nhiều người ở lại. Một nút có thể tự chọn nhảy, vượt, trượt, leo theo vật trước mặt: ghi loại động tác trên từng vật cản, và test từng cặp vật với hướng chạy.
- Hướng dẫn nằm trong trận đầu: mỗi lần một động tác, đúng lúc cần dùng, làm được là ẩn, có nút Bỏ qua. Không bắt đọc trước khi chơi.
- Chữ nhắc phím theo thiết bị vừa dùng; cho đổi phím.
- Cảm ứng: cần ảo hiện dưới ngón trái, nút dưới ngón phải, vuốt chỗ trống để xoay. Dùng `pointerdown` với `setPointerCapture`, xử lý cả `pointercancel`, đặt `touch-action: none`, chừa tai thỏ bằng `env(safe-area-inset-*)`. Nút chỉ hiện khi dùng được. Nên tự khóa mục tiêu khi chơi cảm ứng.

## 6. Chạy mượt trên máy yếu

Đặt ngân sách từ đầu và đo ở mỗi mốc, trên máy yếu nhất cần hỗ trợ. Gợi ý cho card đồ họa tích hợp ở 1080p: 60 FPS, lúc nặng nhất không dưới 45; tối đa 250 draw call và 600 nghìn tam giác; tải lần đầu dưới 25 MB. Game cho điện thoại: model và texture tải lần đầu tối đa 8 MB, khung nặng nhất tối đa 300 nghìn tam giác tính cả bóng đổ (đo theo `h5-performance`).

Nghẽn thường ở số điểm ảnh, không phải số vật thể: hạ độ nét khung 3D, giữ chữ và HUD bằng HTML nên vẫn nét.

```js
// file: quality.js
export const SCALES = [1, 0.85, 0.72, 0.62, 0.5]

/** Đưa thời gian từng khung hình (giây) vào frame(); trả true khi `scale` vừa đổi. */
export function createQuality({ low = 52, high = 58, level = 0, warmup = 1.5 } = {}) {
  const last = SCALES.length - 1
  let warm = warmup, time = 0, frames = 0, calm = 0, wait = 20, raised = false, long = 0, before = null, held = 0
  level = Math.min(last, Math.max(0, Math.floor(level) || 0))
  return {
    get level() { return level },
    get scale() { return SCALES[level] },
    frame(dt) {
      if (dt > 0.09) { // một khung dài là đổi tab hoặc đang tải; nhiều khung dài liền nhau là máy chậm thật
        if (dt > 0.5 || ++long < 6) { time = frames = 0; if (dt > 0.5) long = 0; return false }
      } else long = 0
      if (warm > 0) { warm -= dt; return false }
      time += dt; frames++
      if (time < 1) return false
      const fps = frames / time
      time = frames = 0
      if (held) { if (fps < held * 0.8 || fps >= low) held = 0; else return false }
      if (fps >= low) before = null
      else {
        calm = 0
        if (before && Math.abs(fps - before.fps) > before.fps * 0.03) before.steady = false
        if (before?.steady && (level - before.level >= 2 || level === last)) { // hạ mãi mà tốc độ không đổi: máy tự khóa 30 FPS để tiết kiệm pin, trả lại độ nét
          held = fps
          const back = before.level, moved = back !== level
          before = null; level = back
          return moved
        }
        if (level === last) return false
        before ??= { level, fps, steady: true }
        level++
        if (raised) wait *= 8 // vừa nâng đã tụt: lần sau chờ lâu hơn, không nhấp nhô
        raised = false
        return true
      }
      calm = fps >= high ? calm + 1 : 0
      if (calm >= 5) raised = false
      if (calm >= wait && level > 0) { level--; calm = 0; raised = true; return true }
      return false
    },
  }
}
```

Ngưỡng này cho màn hình 60 Hz; nhớ `level` vào `localStorage` để lần sau khỏi giật mấy giây đầu. Cách khác có lợi, theo thứ tự nên thử:

1. Gộp hình tĩnh cùng vật liệu, `InstancedMesh` cho vật lặp lại; vẽ vật gần trước, nền đất và trời sau cùng.
2. Nhiều đèn đứng yên: tính sẵn vào texture 3D hoặc lightmap thay cho đèn thật.
3. Đám đông: tư thế tính sẵn vào texture, cử động trong shader, xa thì ít chi tiết.
4. Biên dịch shader và nạp texture trong màn hình tải (`renderer.compileAsync`), để đòn đầu tiên không giật.

So sánh trước và sau bằng cách đo **xen kẽ** hai bản; tốc độ máy thay đổi theo nhiệt độ và chương trình khác, nên một lần đo không kết luận được. Thử mà không nhanh hơn thì bỏ.

## 7. Trước khi phát hành

- Kiểm WebGL 2 trước khi tải game; máy không chạy được thì nói rõ phải làm gì. Màn hình tải có tiến độ và báo lỗi khi thiếu tệp.
- `webglcontextlost`: gọi `preventDefault()`, tạm dừng, báo người chơi; `webglcontextrestored` thì vẽ lại. Quá lâu thì mời tải lại trang.
- Thử: đổi tab, đổi cỡ cửa sổ (kể cả cao 0), rút tay cầm, chơi lại 10 lần mà bộ nhớ và `renderer.info.memory` đứng yên.
- Âm thanh chỉ bật sau thao tác đầu tiên của người chơi. Tiếng quan trọng có chữ kèm theo.
- Dữ liệu lưu có số phiên bản; đọc bản hỏng thì về mặc định, không sập.
- Ghi giấy phép mọi model, âm thanh, font **và thư viện nằm trong bản build**.
- Bot đi trọn màn trên bản build thật, console không lỗi, không 404. Ghi sẵn cách quay về bản trước.
- Tốc độ đi phải do người thật duyệt trên điện thoại thật: vừa trên máy tính có thể là quá nhanh trên màn hình nhỏ.
- Chưa thử trên điện thoại thật, Safari hay tay cầm thật thì ghi rõ là chưa thử; giả lập không thay được.
