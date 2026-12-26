---
name: game-landing-page
description: >-
  Trang giới thiệu (landing page) và SEO cho game web: nội dung bot đọc được, thẻ chia sẻ, dữ liệu có cấu trúc VideoGame và VideoObject, video chỉ tải khi bấm và phát được ngay, script kiểm tra trang trước khi đăng. Dùng khi làm trang giới thiệu game, đưa game lên Google, hoặc link chia sẻ hiện sai ảnh.
---

# Trang giới thiệu cho game

Trang game là một canvas: máy tìm kiếm gần như không đọc được gì. Cần một trang HTML tĩnh riêng, có chữ thật, trỏ sang trang chơi.

## 1. Trang có gì

Thứ tự từ trên xuống: tên game kèm một câu nói rõ chơi gì, nút **Chơi** thấy ngay không phải cuộn, video, cách chơi, phím và thao tác cảm ứng, mẹo từng màn, câu hỏi hay gặp (`<details>`), nút Chơi lần nữa.

- HTML tĩnh, không chờ JavaScript. Một `<h1>`. Tiêu đề trang đặt cụm người ta thật sự gõ tìm ("game giải đố 3D miễn phí") trước tên game chưa ai biết.
- Địa chỉ đặt theo chủ đề tìm kiếm, trang chơi ở địa chỉ riêng. Hai trang trỏ qua lại; mỗi trang `canonical` về chính nó.
- **Số liệu trên trang phải lấy từ dữ liệu game** (số màn, tên màn, phím, cách chấm sao). Sinh từ mã, hoặc viết test so chữ trên trang với dữ liệu; đổi game mà quên trang thì test báo.
- Chỉ viết điều có thật. Không tự đặt điểm đánh giá, số người chơi, lời khen; `aggregateRating` giả bị Google phạt.
- Ảnh chụp từ game thật, `width` và `height` đủ để trang không nhảy, `alt` tả cảnh trong ảnh; ảnh dưới màn hình đầu để `loading="lazy"`.

## 2. Thẻ trong `<head>`

```html
<html lang="vi">
<title>Cụm tìm kiếm: Tên Game</title>
<meta name="description" content="Một hoặc hai câu, 70-160 ký tự.">
<link rel="canonical" href="https://vi-du.vn/ten-trang/">
<meta property="og:type" content="website">
<meta property="og:url" content="https://vi-du.vn/ten-trang/">
<meta property="og:title" content="...">
<meta property="og:description" content="...">
<meta property="og:image" content="https://vi-du.vn/og/ten-game.jpg">
<meta property="og:image:width" content="1200"><meta property="og:image:height" content="630">
<meta property="og:image:alt" content="...">
<meta name="twitter:card" content="summary_large_image">
<script type="application/ld+json">
{ "@context": "https://schema.org", "@graph": [
  { "@type": "VideoGame", "name": "Tên Game", "url": "https://vi-du.vn/choi/", "image": "https://vi-du.vn/og/ten-game.jpg", "description": "...",
    "genre": ["Giải đố"], "applicationCategory": "Game", "operatingSystem": "Trình duyệt có WebGL 2", "gamePlatform": "Web browser", "inLanguage": "vi",
    "offers": { "@type": "Offer", "price": "0", "priceCurrency": "VND" }, "author": { "@type": "Person", "name": "..." } },
  { "@type": "VideoObject", "name": "...", "description": "...", "thumbnailUrl": ["https://vi-du.vn/video.webp"], "contentUrl": "https://vi-du.vn/video.mp4",
    "uploadDate": "2026-01-31T09:00:00+07:00", "duration": "PT38S" } ] }
</script>
```

- `og:image` là địa chỉ đầy đủ có `https://`, JPG hoặc PNG 1200x630, dưới 1 MB. Chữ quan trọng nằm giữa vì nhiều nơi cắt mép. Đổi ảnh thì đổi tên file: Facebook, Zalo nhớ ảnh cũ rất lâu.
- `uploadDate` phải có múi giờ. Thêm trang vào `sitemap.xml` và để `robots.txt` cho phép.

## 3. Video nhẹ, phát được ngay

```html
<video controls playsinline preload="none" width="1280" height="720" poster="/video.webp" src="/video.mp4"></video>
```

`preload="none"` để người chỉ xem trang không tải video; `poster` là khung đẹp nhất. Bản 1280x720 dưới 15 MB là đủ; Cloudflare Pages từ chối file trên 25 MB. Dựng video theo skill `game-video`.

Nhiều phần mềm ghi mục lục (`moov`) ở **cuối** file: trình duyệt phải tải gần hết mới phát. Có FFmpeg thì `ffmpeg -i vao.mp4 -c copy -movflags +faststart ra.mp4`. Không có thì chạy `node tools/faststart.mjs vao.mp4 ra.mp4`, không nén lại, không giảm chất lượng:

```js
// file: faststart.mjs
import { readFileSync, writeFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

/** Các hộp MP4 nằm giữa start và end. */
export function boxes(b, start = 0, end = b.length) {
  const out = []
  for (let p = start; p < end;) {
    if (p + 8 > end) throw new Error(`MP4 hỏng ở byte ${p}`)
    let size = b.readUInt32BE(p), head = 8
    if (size === 1) { size = Number(b.readBigUInt64BE(p + 8)); head = 16 } else if (size === 0) size = end - p
    if (size < head || p + size > end) throw new Error(`MP4 hỏng ở byte ${p}`)
    out.push({ type: b.toString('latin1', p + 4, p + 8), start: p, end: p + size, body: p + head })
    p += size
  }
  return out
}
export const ready = (b) => { const t = boxes(b).map((x) => x.type); return t.includes('moov') && t.indexOf('moov') < t.indexOf('mdat') }
const INSIDE = new Set(['moov', 'trak', 'mdia', 'minf', 'stbl'])
/** Đưa moov lên trước mdat; mọi địa chỉ khối hình và tiếng trong đó cộng thêm đúng cỡ của moov. */
export function faststart(b) {
  const top = boxes(b), moov = top.find((x) => x.type === 'moov'), mdat = top.find((x) => x.type === 'mdat')
  if (!moov || !mdat) throw new Error('MP4 thiếu moov hoặc mdat')
  if (top.some((x) => x.type === 'moof')) throw new Error('MP4 chia đoạn (fragmented): dùng FFmpeg')
  if (moov.start < mdat.start) return b
  const index = Buffer.from(b.subarray(moov.start, moov.end)), by = index.length
  const shift = (start, end) => {
    for (const x of boxes(index, start, end)) {
      if (INSIDE.has(x.type)) shift(x.body, x.end)
      else if (x.type === 'stco') for (let i = 0, p = x.body + 8; i < index.readUInt32BE(x.body + 4); i++, p += 4) index.writeUInt32BE(index.readUInt32BE(p) + by, p)
      else if (x.type === 'co64') for (let i = 0, p = x.body + 8; i < index.readUInt32BE(x.body + 4); i++, p += 8) index.writeBigUInt64BE(index.readBigUInt64BE(p) + BigInt(by), p)
    }
  }
  shift(0, by)
  return Buffer.concat([b.subarray(0, mdat.start), index, b.subarray(mdat.start, moov.start), b.subarray(moov.end)])
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [src, out] = process.argv.slice(2)
  if (!src || !out) { console.error('Dùng: node faststart.mjs vao.mp4 ra.mp4'); process.exit(2) }
  const b = faststart(readFileSync(src))
  writeFileSync(out, b)
  console.log(`XONG ${out}: ${(b.length / 1048576).toFixed(1)} MB, phát được ngay khi mới tải phần đầu`)
}
```

## 4. Kiểm tra trước khi đăng

Chạy trên thư mục build, đặt cạnh `faststart.mjs`: `node tools/check-landing.mjs dist https://vi-du.vn/ten-trang/`. Mã thoát 1 khi còn lỗi.

```js
// file: check-landing.mjs
import { existsSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { ready } from './faststart.mjs'

const [dist, address] = process.argv.slice(2)
if (!URL.canParse(address)) { console.error('Dùng: node check-landing.mjs <thư mục build> <https://tên-miền/đường-dẫn-trang/>'); process.exit(2) }
const { origin, href: page } = new URL(address), bad = [], check = (ok, what) => { if (!ok) bad.push(what) }
const plain = (s) => s.replace(/&quot;/g, '"').replace(/&#39;|&apos;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&')
/** File trong bản build ứng với một địa chỉ cùng tên miền; null khi thiếu, undefined khi là trang khác. */
const fileOf = (href) => {
  let u
  try { u = new URL(plain(href), page) } catch { return null }
  if (!/^https?:$/.test(u.protocol) || u.origin !== origin) return undefined
  const f = join(dist, decodeURIComponent(u.pathname))
  return [f, join(f, 'index.html'), f.replace(/[\\/]$/, '') + '.html'].find((x) => existsSync(x) && statSync(x).isFile()) ?? null
}
const file = fileOf(page)
if (!file) { console.error('Không thấy trang trong bản build: ' + page); process.exit(1) }
const html = readFileSync(file, 'utf8').replace(/<!--[\s\S]*?-->/g, ''), body = html.replace(/<(script|style)\b[\s\S]*?<\/\1>/gi, '')
const tags = (name) => [...html.matchAll(new RegExp(`<${name}\\b(?:"[^"]*"|'[^']*'|[^'">])*>`, 'gi'))].map((m) => Object.fromEntries([...m[0].matchAll(/([\w:-]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+)))?/g)].slice(1).map(([, k, a, b, c]) => [k.toLowerCase(), plain(a ?? b ?? c ?? '')])))
const metas = tags('meta'), meta = (k) => metas.find((m) => m.name === k || m.property === k)?.content ?? ''
/** Cỡ thật của ảnh JPG hoặc PNG. */
function pictureSize(b) {
  if (b.toString('latin1', 1, 4) === 'PNG') return [b.readUInt32BE(16), b.readUInt32BE(20)]
  if (b[0] !== 0xff || b[1] !== 0xd8) return null
  for (let p = 2; p + 9 < b.length;) {
    if (b[p] !== 0xff) return null
    const type = b[p + 1]
    if (type === 0xff) { p++; continue }
    if (type >= 0xc0 && type <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(type)) return [b.readUInt16BE(p + 7), b.readUInt16BE(p + 5)]
    p += 2 + b.readUInt16BE(p + 2)
  }
  return null
}

const title = plain(/<title>([^<]*)<\/title>/i.exec(html)?.[1] ?? '').trim(), about = meta('description')
check(tags('html')[0]?.lang, 'thẻ <html> thiếu lang')
check(title.length >= 10 && title.length <= 70, `tiêu đề ${title.length} ký tự, nên 10-70`)
check(about.length >= 70 && about.length <= 170, `mô tả ${about.length} ký tự, nên 70-160`)
check((body.match(/<h1\b/gi) ?? []).length === 1, 'cần đúng một <h1>')
check(!/noindex/i.test(meta('robots')), 'trang đang chặn máy tìm kiếm (noindex)')
check(tags('link').find((l) => l.rel === 'canonical')?.href === page, `canonical phải là ${page}`)
check(body.replace(/<[^>]*>/g, ' ').replace(/\s+/g, ' ').trim().length >= 600, 'trang có quá ít chữ trong HTML tĩnh (dưới 600 ký tự)')
for (const k of ['og:type', 'og:title', 'og:description', 'og:image', 'og:image:alt', 'twitter:card']) check(meta(k), 'thiếu ' + k)
check(meta('og:url') === page, 'og:url phải trùng canonical')
const cover = meta('og:image')
if (cover) {
  const f = fileOf(cover), size = f && pictureSize(readFileSync(f))
  check(/^https:\/\//.test(cover), 'og:image phải là địa chỉ đầy đủ có https://')
  check(f !== null, 'og:image không có trong bản build: ' + cover)
  if (f) {
    check(size, 'og:image phải là JPG hoặc PNG')
    check(!size || (size[0] === 1200 && size[1] === 630), `og:image cỡ ${size?.join('x')}, cần 1200x630`)
    check(!size || !meta('og:image:width') || (Number(meta('og:image:width')) === size[0] && Number(meta('og:image:height')) === size[1]), 'og:image:width, og:image:height khác cỡ thật của ảnh')
    check(statSync(f).size < 1048576, 'og:image nặng hơn 1 MB')
  }
}
const nodes = []
for (const [, text] of html.matchAll(/<script\b[^>]*application\/ld\+json[^>]*>([\s\S]*?)<\/script>/gi)) {
  try { const d = JSON.parse(text); nodes.push(...[d].flat().flatMap((x) => x['@graph'] ?? [x])) } catch (e) { bad.push('JSON-LD hỏng: ' + e.message) }
}
const kind = (t) => nodes.filter((n) => [n['@type']].flat().includes(t)), videos = tags('video'), sources = videos.length ? [...videos.map((v) => v.src), ...tags('source').map((s) => s.src)].filter(Boolean) : []
check(kind('VideoGame').some((g) => g.name && g.url), 'thiếu JSON-LD VideoGame có name và url')
if (videos.length) check(kind('VideoObject').length, 'có video nhưng thiếu JSON-LD VideoObject')
for (const v of kind('VideoObject')) {
  for (const k of ['name', 'description', 'thumbnailUrl', 'uploadDate']) check(v[k], 'VideoObject thiếu ' + k)
  check(!v.uploadDate || /T[\d:.]+(Z|[+-]\d{2}:\d{2})$/.test(v.uploadDate), 'uploadDate phải có giờ và múi giờ')
  for (const u of [v.contentUrl, v.thumbnailUrl].flat().filter(Boolean)) check(/^https:\/\//.test(u) && fileOf(u) !== null, 'VideoObject trỏ tới file không có: ' + u)
}
for (const v of videos) { check(v.preload === 'none', '<video> cần preload="none"'); check(v.poster, '<video> thiếu poster'); check('playsinline' in v, '<video> thiếu playsinline: iPhone sẽ mở toàn màn hình') }
for (const s of sources) {
  const f = fileOf(s)
  if (!f || !/\.mp4$/i.test(f)) continue
  const b = readFileSync(f)
  check(b.length <= 25 * 1048576, `${s} nặng ${(b.length / 1048576).toFixed(1)} MB, quá 25 MB`)
  try { check(ready(b), `${s}: mục lục nằm cuối file, chạy faststart.mjs`) } catch (e) { bad.push(`${s}: ${e.message}`) }
}
for (const i of tags('img')) { check('alt' in i, '<img> thiếu alt: ' + i.src); check(i.width && i.height, '<img> thiếu width, height: ' + i.src) }
const used = [...tags('a').map((x) => x.href), ...tags('link').filter((l) => !/preconnect|dns-prefetch/.test(l.rel ?? '')).map((x) => x.href), ...tags('img').map((x) => x.src), ...tags('script').map((x) => x.src), ...sources, ...videos.map((v) => v.poster)]
for (const h of new Set(used.filter((h) => h && !h.startsWith('#')))) check(fileOf(h) !== null, 'liên kết hỏng: ' + h)
const map = join(dist, 'sitemap.xml'), robots = join(dist, 'robots.txt')
check(existsSync(map) && plain(readFileSync(map, 'utf8')).includes(`<loc>${page}</loc>`), 'sitemap.xml chưa có ' + page)
check(!existsSync(robots) || !/^User-agent:\s*\*\s*(?:\r?\n(?!User-agent).*)*?\r?\nDisallow:\s*\/\s*$/im.test(readFileSync(robots, 'utf8')), 'robots.txt đang chặn cả trang')
for (const b of bad) console.log('LỖI ' + b)
console.log(bad.length ? `CHƯA ĐẠT ${page}: ${bad.length} lỗi` : `ĐẠT ${page}`)
process.exit(bad.length ? 1 : 0)
```

Trang chơi nằm ở dự án khác thì script báo liên kết hỏng: chép bản build của cả hai vào một thư mục như lúc đăng rồi kiểm.

## 5. Sau khi đăng

- Mở địa chỉ thật bằng cửa sổ ẩn danh, bấm Chơi, bấm video. Dán link vào Zalo, Facebook xem ảnh và tiêu đề.
- [Rich Results Test](https://search.google.com/test/rich-results) đọc dữ liệu có cấu trúc; gửi `sitemap.xml` trong Google Search Console. Phần này cần tài khoản của người dùng.
- Google lập chỉ mục sau vài ngày tới vài tuần, không ai hứa được thứ hạng. Đừng báo "đã lên Google" khi chưa thấy trong kết quả tìm kiếm.
