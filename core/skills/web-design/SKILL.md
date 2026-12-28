---
name: web-design
description: >-
  Chọn và dùng công cụ thiết kế giao diện web: Hallmark cho trang web mới (landing page, trang giới thiệu, website), UI UX Pro Max cho dashboard, trang quản trị, ứng dụng và giao diện đang có; kiểm font đủ dấu tiếng Việt, tự soi lỗi, phần dự phòng khi chưa cài công cụ nào. Dùng khi làm trang web mới, làm lại hoặc chỉnh giao diện.
---

# Thiết kế giao diện: Hallmark hay UI UX Pro Max

## 1. Chọn: mỗi việc chỉ một công cụ dẫn dắt

| Việc | Dẫn dắt |
| :--- | :--- |
| Trang web mới để người lạ đọc: landing page, giới thiệu, bán hàng, portfolio | `hallmark` |
| Người dùng yêu cầu **làm lại** cả trang web | `hallmark`, chế độ `redesign <đường dẫn>` |
| Dashboard, trang quản trị, form nhiều bước, ứng dụng web, mobile, desktop | `ui-ux-pro-max` |
| Sửa một phần giao diện đang có | `ui-ux-pro-max` để tra cứu, giữ màu và font của project |
| Đổi màu nút, sửa chữ, chỉnh khoảng cách | Không cần, làm theo kiểu sẵn có |

`pxh engine plan` đã in công cụ nào và đã cài ở đâu; người dùng gọi đích danh công cụ nào thì theo họ. Không để hai công cụ cùng chọn màu, font hay bố cục cho một trang: kết quả sẽ chắp vá.

Website vừa có trang giới thiệu vừa có phần quản trị: Hallmark làm trang giới thiệu trước, chốt màu và font vào `design.md`; phần quản trị dùng UI UX Pro Max nhưng lấy màu và font từ `design.md`.

## 2. Đã cài chưa

Tìm `SKILL.md` trong thư mục `hallmark` hoặc `ui-ux-pro-max` ở `.claude/skills`, `.agents/skills`, `.cursor/skills` của project, rồi của thư mục người dùng. Có mà công cụ AI không tự nhận thì mở thẳng file `SKILL.md` đó và làm theo.

Chưa cài: đây là mã của bên thứ ba, tải từ mạng. **Chờ người dùng đồng ý rồi mới cài.** Gộp câu hỏi cài với các câu hỏi ở mục 3 vào một tin nhắn.

- Hallmark (cần Node 18): `npx skills add nutlope/hallmark -g`. Bỏ `-g` để cài riêng cho project. Trong Claude Code có thể dùng `/plugin marketplace add nutlope/hallmark` rồi `/plugin install hallmark@hallmark`.
- UI UX Pro Max (cần Python 3), chọn một:
  - Claude Code: `/plugin marketplace add nextlevelbuilder/ui-ux-pro-max-skill` rồi `/plugin install ui-ux-pro-max@ui-ux-pro-max-skill`.
  - GitHub CLI: `gh skill install nextlevelbuilder/ui-ux-pro-max-skill ui-ux-pro-max --agent claude-code --scope project`, đổi `--agent` theo công cụ đang dùng.
  - npm: `npm install -g ui-ux-pro-max-cli` rồi `uipro init --ai <agent>` trong project.

Người dùng không cài: dùng công cụ còn lại nếu đã có, không thì làm theo mục 6. Không dừng việc chỉ vì thiếu công cụ.

## 3. Dùng Hallmark

- Hỏi **một lần**: có ảnh, số liệu, logo thật nào dùng được; khách là ai; khách bấm vào đâu; giọng điệu. Người dùng nói "cứ làm" hoặc đề đã đủ ý thì tự chọn và nói đã chọn gì.
- Không bịa số khách hàng, lời khen, giải thưởng, logo đối tác. Chưa có thì bỏ phần đó.
- Project đã có trang khác: màu, font, nút lấy theo project. Có `design.md` thì theo `design.md`.
- **Chọn theme đủ dấu tiếng Việt.** Với bản 2.0.0, font trong các theme sau đều có tiếng Việt trên Google Fonts:
  - editorial: almanac, brutal, editorial, formwork, garden, hedgerow, ink, manifesto, solstice, vellum
  - modern-minimal: blueprint, cobalt, dusk, vantage, wayfind
  - playful: overprint, pasteup, piste
  - atmospheric: midnight
- Vẫn chạy `deal` để lấy ba theme rồi ưu tiên theme có trong danh sách. Không có theme nào thì `--reroll 1`, hoặc giữ theme và thay riêng font thiếu dấu bằng font cùng kiểu có dấu.
- Giới hạn chữ của Hallmark tính theo tiếng Anh. Tiếng Việt mỗi tiếng là một từ nên dùng giới hạn **ký tự**: tiêu đề chính tối đa 50 ký tự. Bị báo quá số từ mà câu đã gọn thì ghi lý do bỏ qua, không cắt cho sai nghĩa.
- Ảnh mẫu lấy từ thư viện của Hallmark phải ghi nguồn ở chân trang; nói với người dùng ảnh nào cần thay.

## 4. Dùng UI UX Pro Max

- Tra theo sản phẩm và công nghệ thật của project (React, Flutter, WPF...), lấy đúng phần cần, không đọc cả kho.
- Màn hình làm việc: bảng trước thẻ, đủ bốn trạng thái (đang tải, trống, lỗi, có dữ liệu), thao tác xóa phải hỏi lại hoặc hoàn tác được.
- Giao diện đang có: chỉ sửa phần được giao, dùng lại biến màu và component sẵn có. Gợi ý của công cụ trái với kiểu của project thì theo project.

## 5. Kiểm tra trước khi báo xong

1. **Dấu tiếng Việt.** Lưu script dưới đây vào `tools/check-vn-fonts.mjs` rồi chạy `node tools/check-vn-fonts.mjs <file hoặc thư mục>` (cần mạng; mã thoát 1 khi thiếu). Font thiếu dấu không báo lỗi gì: trình duyệt lấy font khác cho riêng chữ có dấu nên một từ có hai kiểu chữ.

```js
// file: check-vn-fonts.mjs
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'

const SKIP = new Set(['node_modules', '.git', '.next', '.hallmark', 'dist', 'build'])
const files = (p) => (statSync(p).isFile() ? [p] : readdirSync(p, { withFileTypes: true }).filter((e) => !SKIP.has(e.name)).flatMap((e) => (e.isDirectory() ? files(join(p, e.name)) : /\.(html?|css|scss|[cm]?[jt]sx?|vue|svelte|astro|php|md)$/i.test(e.name) ? [join(p, e.name)] : [])))
const google = new Set(), next = [], other = new Set()
for (const f of process.argv.slice(2).flatMap(files)) {
  const s = readFileSync(f, 'utf8').replace(/&amp;/g, '&')
  for (const [url] of s.matchAll(/fonts\.googleapis\.com\/css2?\?[^"'`)\s>]+/g)) for (const [, v] of url.matchAll(/[?&]family=([^&]+)/g)) for (const one of v.split('|')) google.add(one)
  if (/next\/font\/google/.test(s)) for (const [, list] of s.matchAll(/subsets\s*:\s*\[([^\]]*)\]/g)) next.push([f, /vietnamese/.test(list)])
  for (const [host] of s.matchAll(/api\.fontshare\.com|use\.typekit\.net|fonts\.bunny\.net/g)) other.add(host)
  if (/@font-face/.test(s)) other.add('@font-face trong ' + f)
}
let bad = 0
const say = (ok, text) => { if (!ok) bad++; console.log((ok ? 'ĐỦ    ' : 'THIẾU ') + text) }
for (const [f, ok] of next) say(ok, `next/font trong ${f}${ok ? '' : ": thêm 'vietnamese' vào subsets"}`)
await Promise.all([...google].map(async (family) => {
  const name = decodeURIComponent(family.split(':')[0].replace(/\+/g, ' '))
  try {
    // Google chỉ chia theo bộ chữ khi trình duyệt đủ mới.
    const r = await fetch('https://fonts.googleapis.com/css2?family=' + family, { headers: { 'user-agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/130.0 Safari/537.36' }, signal: AbortSignal.timeout(15000) })
    say(r.ok && /U\+1EA0/i.test(await r.text()), name + (r.ok ? '' : ` (Google trả ${r.status}: sai tên hoặc sai độ đậm)`))
  } catch (e) { say(false, `${name} (chưa kiểm được: ${e.message})`) }
}))
for (const o of other) console.log('TỰ XEM ' + o + ': mở trang, soi chữ "Ế Ộ Ữ Ặ đ ơ ư"')
if (!google.size && !next.length && !other.size) console.log('Không thấy font tải về: trang dùng font của máy')
process.exit(bad ? 1 : 0)
```

2. `<html lang="vi">`; tiêu đề lớn `line-height` từ 1.15 và không bị `overflow: hidden` cắt, nếu không dấu của "Ế", "Ộ", "Ặ" sẽ mất.
3. Đã cài Hallmark thì soi lỗi cho cả trang làm bằng công cụ kia: `node <thư mục hallmark>/scripts/sloplint.mjs <file> --render`, thêm `--scope app` với dashboard và ứng dụng. Trang không do Hallmark làm thì bỏ qua lỗi số 20 (thiếu dòng ghi chú riêng của Hallmark ở đầu CSS); chỉ sửa lỗi trong phần được giao.
4. Mở trang ở 375, 768 và 1280 px, **xem ảnh chụp**: không cuộn ngang, nút chính thấy ngay, bấm được bằng bàn phím, console không lỗi. Không mở được trình duyệt thì nói rõ là chưa xem.
5. Bấm thử nút chính và form. Form chưa nối server thì không được hiện "gửi thành công".

## 6. Dự phòng khi không có công cụ nào

Trước khi viết CSS, ghi năm dòng: khách là ai, việc chính trên trang, một ý tưởng hình ảnh riêng của nơi này, bảng màu (nền, chữ, một màu nhấn), cặp font đủ dấu tiếng Việt. Rồi giữ các luật sau:

- Màu, font, khoảng cách khai báo thành biến ở `:root`, không ghi thẳng trong từng chỗ.
- Tránh các dấu hiệu "AI làm": nền chuyển tím sang xanh, ba thẻ giống nhau có biểu tượng emoji, thẻ lồng trong thẻ, nhãn nhỏ in hoa trên mọi tiêu đề, mọi thứ đều căn giữa.
- Màn hình đầu: một tiêu đề, một câu, một nút chính, thấy hết ở 1280x800 và trên điện thoại.
- Chữ nội dung từ 16 px, tương phản từ 4.5:1, `:focus-visible` rõ, có `prefers-reduced-motion`.
- Các phần của trang lấy từ việc thật của khách (thực đơn, bảng giá, giờ mở cửa, bản đồ), không theo khuôn "ba tính năng, lời khen, câu hỏi".
