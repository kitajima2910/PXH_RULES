---
name: microsoft-store
description: >-
  Đưa game hoặc web app (PWA) lên Microsoft Store: tạo đúng loại sản phẩm, đóng gói MSIX bằng PWABuilder, kiểm tra mã nhận dạng và ảnh, điền phiếu nộp, khai độ tuổi, cập nhật sau khi lên Store. Dùng khi người dùng muốn phát hành ứng dụng web cho Windows.
---

# Đưa web lên Microsoft Store

Gói trên Store chỉ là lớp vỏ mở trang web thật, nên trang phải chạy HTTPS, cài được và chơi được khi mất mạng: **làm xong skill `offline-pwa` trước**. Theo [quy định 10.1.1](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies), người nộp phải là chủ tên miền hoặc chủ trang.

AI chuẩn bị file, chữ và kiểm tra. **Người dùng tự làm** mọi việc trong tài khoản: đăng ký, xác minh giấy tờ, giữ tên, trả lời phiếu độ tuổi, bấm nộp. Không xin mật khẩu hay mã đăng nhập.

## 1. Tài khoản và tên

1. Đăng ký cá nhân miễn phí **chỉ khi vào từ https://storedeveloper.microsoft.com** và chọn "Individual developer"; vào lối khác sẽ gặp luồng cũ ([nguồn](https://learn.microsoft.com/en-us/windows/apps/publish/whats-new-individual-developer)).
2. Partner Center → New product. **Game phải chọn "MSIX or PWA game"**. Tài liệu của Microsoft chỉ nhắc "MSIX or PWA app", nhưng loại đó không có mục Games, không đổi được về sau, và tên đã giữ sẽ kẹt ở đó.
3. Giữ tên sớm. Rồi vào Product management → Product Identity, gửi ba dòng: Package ID, Publisher ID (`CN=...`), Publisher display name. Đây không phải bí mật. Lưu vào `store/identity.json`:

```json
{ "name": "Tên đã giữ", "packageId": "...", "publisherId": "CN=...", "publisherDisplayName": "..." }
```

## 2. Đóng gói

Vào https://www.pwabuilder.com, nhập địa chỉ trang, chọn Package For Stores → Windows, điền ba mã trên. Kết quả có `.msixbundle` (Windows 10 bản 2004 trở lên) và có thể có `.classic.appxbundle` (Windows 10 cũ hơn).

- Số phiên bản của gói tách khỏi phiên bản game. Bắt đầu từ `1.0.1`; bản classic nên thấp hơn một số. Lần sau tăng số ở giữa (`1.1.1`) để hai gói không trùng số đã nộp.
- Đóng gói sau khi manifest và icon đã lên trang thật, vì PWABuilder đọc từ đó.
- PWABuilder là dịch vụ ngoài và có lúc ngừng nhiều ngày: đừng để sát hạn mới đóng gói.
- Không đưa gói vào git.

## 3. Hình và chữ

Đặt trong `store/`, chụp từ game thật, không vẽ giả cảnh không có trong game. Theo [quy định ảnh](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images):

| File | Cỡ | Ghi chú |
|---|---|---|
| `1-*.png` tới `10-*.png` | từ 1366×768 tới 3840×2160 | Bắt buộc ít nhất 1, nên có 4 trở lên |
| `poster-*.png` | 720×1080 hoặc 1440×2160 | Rất nên có cho game |
| `box-*.png` | 1080×1080 hoặc 2160×2160 | |
| `icon-300.png` | 300×300 | Rất nên có |

Mọi ảnh là PNG, tối đa 50 MB. Có video giới thiệu trong trang Store của game thì cần thêm ảnh 1920×1080 hoặc 3840×2160 (Super hero art).

Viết sẵn `store/listing.md`: tên, mô tả ngắn, mô tả, tính năng, từ khóa, địa chỉ quyền riêng tư. Chỉ ghi điều game có thật; "chơi offline" phải kèm "sau lần mở đầu tiên". Người dùng duyệt trước khi nộp.

```js
// file: check-store.mjs
// node tools/check-store.mjs store [public/manifest.webmanifest] [goi.msixbundle ...]
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

const [dir = 'store', manifest = 'public/manifest.webmanifest', ...packages] = process.argv.slice(2), bad = []
const png = (f) => { const b = existsSync(f) ? readFileSync(f) : Buffer.alloc(0); return b.length > 24 && b.readUInt32BE(0) === 0x89504e47 ? [b.readUInt32BE(16), b.readUInt32BE(20)] : null }
const need = (ok, why) => { if (!ok) bad.push(why) }

if (!existsSync(manifest)) bad.push(`không có ${manifest}`)
else {
  const m = JSON.parse(readFileSync(manifest, 'utf8')), at = new URL('https://x.example/app/manifest'), icons = m.icons ?? []
  for (const k of ['id', 'name', 'short_name', 'description', 'lang', 'start_url', 'scope', 'display', 'theme_color', 'background_color']) need(m[k], `manifest thiếu ${k}`)
  need(['standalone', 'fullscreen', 'minimal-ui'].includes(m.display), 'display không phải dạng ứng dụng')
  need(new URL(m.start_url ?? './', at).href.startsWith(new URL(m.scope ?? './', at).href), 'start_url nằm ngoài scope')
  for (const [size, use] of [[192, 'any'], [512, 'any'], [512, 'maskable']]) need(icons.some((i) => i.sizes === `${size}x${size}` && (i.purpose ?? 'any').split(' ').includes(use)), `thiếu icon ${size} ${use}`)
  for (const i of icons.filter((i) => i.type === 'image/png')) { const real = png(join(dirname(manifest), i.src))?.join('x'); need(real === i.sizes, `${i.src}: ghi ${i.sizes}, thật là ${real ?? 'không có file PNG'}`) }
}
const files = existsSync(dir) ? readdirSync(dir).filter((f) => /\.(png|jpe?g|webp)$/i.test(f)) : [], shots = files.filter((f) => /^\d+-/.test(f))
need(shots.length >= 1 && shots.length <= 10, `có ${shots.length} ảnh màn hình, cần từ 1 tới 10`)
if (shots.length && shots.length < 4) console.log('Nên có từ 4 ảnh màn hình')
for (const f of files) {
  const size = png(join(dir, f)), text = size?.join('x')
  if (!size) { bad.push(`${f}: không phải PNG`); continue }
  need(statSync(join(dir, f)).size <= 50e6, `${f}: quá 50 MB`)
  if (shots.includes(f)) need(Math.max(...size) >= 1366 && Math.min(...size) >= 768 && Math.max(...size) <= 3840 && Math.min(...size) <= 2160, `${f}: ${text} ngoài khoảng cho phép`)
  for (const [start, ...ok] of [['poster-', '720x1080', '1440x2160'], ['box-', '1080x1080', '2160x2160'], ['icon-', '300x300']]) if (f.startsWith(start)) need(ok.includes(text), `${f}: ${text}, phải là ${ok.join(' hoặc ')}`)
}
for (const start of ['poster-', 'box-', 'icon-']) if (!files.some((f) => f.startsWith(start))) console.log(`Nên có thêm ảnh ${start}*.png`)

/** Tên và mã nằm trong gói bên trong bundle; bsdtar của Windows và macOS đọc được cả hai lớp. */
const tar = process.platform === 'win32' ? join(process.env.SystemRoot, 'System32', 'tar.exe') : 'tar', run = (...args) => execFileSync(tar, args, { maxBuffer: 1e9, stdio: ['ignore', 'pipe', 'ignore'] })
function identity(file) {
  const names = run('-tf', file).toString().split(/\r?\n/)
  if (names.includes('AppxManifest.xml')) return run('-xOf', file, 'AppxManifest.xml').toString('utf8').replace(/&#x([0-9a-f]+);/gi, (_, h) => String.fromCodePoint(parseInt(h, 16))).replaceAll('&amp;', '&')
  const inner = names.find((n) => /\.(msix|appx)$/i.test(n)), copy = join(dir, '.goi-trong.tmp')
  if (!inner) throw new Error('không phải gói MSIX')
  try { writeFileSync(copy, run('-xOf', file, inner)); return identity(copy) } finally { rmSync(copy, { force: true }) }
}
for (const p of packages) {
  const own = JSON.parse(readFileSync(join(dir, 'identity.json'), 'utf8'))
  try { const x = identity(p); for (const k of ['name', 'packageId', 'publisherId', 'publisherDisplayName']) need(own[k] && x.includes(own[k]), `${p}: sai ${k}`); console.log(`${p}: phiên bản ${x.match(/<Identity[^>]*\sVersion="([^"]+)"/)?.[1]}`) } catch (e) { bad.push(`${p}: không đọc được gói (${e.message.split('\n')[0]})`) }
}
console.log(bad.length ? 'KHÔNG ĐẠT\n- ' + bad.join('\n- ') : 'Đạt')
process.exit(bad.length ? 1 : 0)
```

## 4. Phiếu nộp

| Mục | Điền |
|---|---|
| Packages | Tải gói lên. Cảnh báo `runFullTrust` là [bình thường với PWABuilder](https://github.com/pwa-builder/PWABuilder/blob/main/docs/builder/windows.md) |
| Device family | Chỉ chọn loại máy đã thử thật, thường là Windows 10/11 Desktop |
| Properties | Nhóm Games và thể loại. Hỏi thu thập thông tin cá nhân: trả lời theo kết nối thật đã ghi lại (máy chủ nhận IP, bộ đếm lượt xem). Dán địa chỉ quyền riêng tư |
| Age ratings (IARC) | Soạn bảng câu hỏi, gợi ý trả lời và căn cứ trong game; **người dùng đọc và tự xác nhận**, không trả lời thay |
| Submission options | Lý do dùng `runFullTrust`, mẫu bên dưới |
| Additional testing information | Cách chơi trong 3 câu bằng tiếng Anh, không cần tài khoản, lần đầu cần mạng |

```text
This is a Progressive Web App packaged with PWABuilder and hosted by Microsoft Edge. runFullTrust is required by the Edge PWA host to launch the app. The app itself does not access files, devices or system settings.
```

Chỉ dùng câu trên khi nó đúng với ứng dụng.

**Trước khi nộp**, người dùng cài thử trên máy thật: mở từ Start thành cửa sổ riêng, chơi có tiếng, đóng mở lại còn tiến độ, ngắt mạng vẫn chơi, gỡ sạch. Bị trả lại thì lấy nguyên văn lý do rồi mới sửa.

## 5. Sau khi lên Store

| Muốn đổi | Nộp lại? |
|---|---|
| Nội dung trang: màn chơi, hình, nhạc, sửa lỗi | Không, người dùng nhận ở lần mở sau |
| Tên, icon, màu: mọi thứ trong manifest | Có: đưa lên web trước, rồi đóng gói lại với số cao hơn |
| Ảnh, mô tả, giá trên Store | Có, dùng lại gói cũ |
| Địa chỉ trang | **Tránh**: bản đã cài hỏng và người chơi mất tiến độ |

Thêm quảng cáo, mua bán, tài khoản, trò chuyện hay nội dung nặng hơn thì phải khai lại độ tuổi và sửa trang quyền riêng tư **trước** khi phát hành.
