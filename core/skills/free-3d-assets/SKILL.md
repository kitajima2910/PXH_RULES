---
name: free-3d-assets
description: >-
  Tìm, kiểm tra giấy phép, tải và tối ưu model 3D miễn phí được phép kinh doanh (nhân vật, đồ vật, cảnh, hoạt ảnh) cho game và web 3D. Dùng khi cần model đẹp mà không tự dựng.
---

# Free 3D Assets (được phép kinh doanh)

Dùng model làm sẵn khi cần nhân vật, khuôn mặt, cây cối, đồ vật đẹp. Chỉ tự dựng bằng `blender-pipeline` khi không tìm được model hợp hoặc hình khối đơn giản.

## 1. Chọn nguồn

Giấy phép dưới đây đọc ngày 2026-12-25 (bảo tàng, 3DLabTools: 2027-01-01). Trang có thể đổi, nên đọc lại giấy phép của đúng model lúc tải.

| Cần | Nguồn | Giấy phép | Cách lấy |
|---|---|---|---|
| Đồ vật, nhà, xe, đồ ăn phong cách hoạt hình | [Grab3D](https://grab3d.com/developers/) `tier: lightweight` | CC0 | AI tự tải qua API, xem mục 3 |
| Nhân vật chi tiết, có xương, đi và chạy | Grab3D `tier: high-detail` | CC0, có nội dung do AI tạo | AI tự tải, **bắt buộc giảm lưới** (mục 4) |
| Thư viện hoạt ảnh; nhân vật cách điệu có bề mặt mịn (**bỏ qua các bộ low-poly** của trang này) | [Quaternius](https://quaternius.com/) | Đa số CC0; vài bộ mới là QAL (xem trang từng bộ) | Link Google Drive hoặc itch.io: nhờ người dùng tải |
| Người thật, mặt cử động (chớp mắt, cười, nói), nhẹ | [Microsoft Rocketbox](https://github.com/microsoft/Microsoft-Rocketbox) | MIT | FBX `*_facial.fbx` + thư mục `Textures` trên GitHub |
| Người thật tùy chỉnh dáng, tóc, quần áo, hơn 200 hoạt ảnh | [Ara 3D Gen](https://ara3dgen.com/characters/) | Mã nguồn MIT, dữ liệu nhân vật CC0 | Người dùng bấm tải GLB; `npx ara3d` là chương trình ngoài, phải hỏi trước khi chạy |
| Đồ vật, đá, gốc cây tả thực (**không lấy cây to**: một cây tới 17 triệu tam giác, 905 MB) | [Poly Haven](https://polyhaven.com/models) | CC0 | AI tự tải bằng `poly-haven.mjs`, xem mục 3 |
| Cây tả thực, bụi, rừng | Skill `game-trees` (EZ-Tree) | MIT | Tự sinh ra GLB nhẹ |
| Cây hoạt hình | Grab3D `tier: lightweight` | CC0 | AI tự tải qua API |
| Đồ cổ thật của bảo tàng, nhất là châu Á: tượng Phật, tiên nhân, sư tử đá, đỉnh đồng, đỉnh hương | Smithsonian, Cleveland, Minneapolis (`artsmia`) và hai bảo tàng khác, qua Sketchfab | CC0 | Tìm bằng `museum-asset.mjs model`; người dùng đăng nhập Sketchfab bấm tải |
| Tranh, hoa văn, áo bào làm tranh treo, họa tiết, nền giao diện (ảnh 2D) | [Cleveland Museum of Art](https://www.clevelandart.org/open-access) | CC0 | AI tự tải, `museum-asset.mjs image` |
| Nguồn bổ sung khi các nguồn trên không có | [3DLabTools, **chỉ bộ CC0**](https://3dlabtools.com/resources/collections/cc0-3d-models) | CC0 ở bộ này; phần còn lại xem mục 2 | Người dùng đăng nhập bấm tải; không viết script (`robots.txt` chặn API) |
| Vật liệu PBR | [ambientCG](https://ambientcg.com/), Poly Haven | CC0 | Tải bản 1K hoặc 2K |

**Tuyệt đối không dùng model low-poly cho game**, dù miễn phí và nhẹ. Xét bằng mắt ở góc máy chơi: viền gãy khúc, lộ từng mặt phẳng, mảng màu phẳng không texture là low-poly, kể cả khi có 6.000 tam giác. Ghép khối cầu, bầu dục, nón đã làm mịn thành người hay cây cũng không đạt. Tên, tag hoặc `style` ghi low-poly thì loại ngay. Chỉ kết luận "không có model đạt" sau khi đã thử ít nhất 3 từ khóa ở 2 nguồn; khi đó báo người dùng kèm từ khóa đã thử.

Một cảnh chỉ nên dùng một phong cách, tốt nhất một nguồn. Trộn hoạt hình với tả thực thì từng model đẹp vẫn ra cảnh xấu.

**Phong cách châu Á, tu tiên:** tới 2027-01-01 chưa tìm thấy bộ CC0 trọn gói, `xianxia`, `wuxia`, `hanfu` đều ra 0 kết quả. Tìm theo từng món rồi ghép, đừng báo "không có":

- Linh thú: Grab3D `chinese-dragon`, `phoenix`, `kitsune-fox` (AI tạo, 800.000 tam giác, chưa có xương: giảm lưới, gắn xương).
- Nội thất tả thực: Poly Haven, từ khóa `chinese`, `katana`, `lantern`, `tea`. Tượng, đỉnh đồng, bia đá: bảo tàng, từ khóa `dragon`, `immortal`, `lion`, `incense`, `buddha`.
- Nhân vật: thân Rocketbox cộng đạo bào dựng theo `character-outfits`. Cung điện, núi bay, pháp bảo: dựng bằng `blender-pipeline`.
- Nhà Nhật, trúc, hoa anh đào của Grab3D là hoạt hình màu kẹo: không đặt chung với đồ tả thực ở trên.

**Đề có tượng, đồ cổ, pháp khí, đồ thờ, bia đá:** chạy `museum-asset.mjs model` (mục 3) trước khi tự dựng. Model bảo tàng phải đăng nhập mới tải được, đó không phải lý do bỏ qua: ghi tối đa 3 món hợp nhất vào `MODEL_CAN_TAI.md` rồi chép vào báo cáo cuối, mỗi món gồm tên, link, dùng vào đâu trong game, và nhờ họ bấm tải GLB rồi đặt vào `.asset-cache/`. Trong lúc chờ vẫn làm tiếp bằng model tự tải được.

**TRELLIS (Microsoft) không phải kho model.** Nó là AI tạo model từ ảnh, cần GPU NVIDIA từ 16 GB (TRELLIS.2: 24 GB) và Linux. Mã và model là MIT nhưng bước xuất GLB dùng `nvdiffrast`, giấy phép chỉ cho dùng phi thương mại. Không dùng cho sản phẩm kinh doanh nếu người dùng chưa tự xác nhận được giấy phép này.

## 2. Cổng giấy phép: kiểm tra trước khi tải

- **Dùng được:** CC0, MIT (giữ kèm file giấy phép), QAL (dùng trong game bán được, không phát tán file gốc thành bộ asset).
- **Dùng được nếu ghi công:** CC BY. Phải ghi tên tác giả trong màn hình CREDITS của game; xem mục "Hiện CREDITS trong game".
- **Hỏi người dùng:** CC BY-SA, GPL, "royalty free" không có văn bản, QAL khi repo game công khai file gốc.
- **Không dùng:** có chữ NC, "personal use", "editorial", "research only"; model không ghi giấy phép; model rip từ game hoặc phim.
- Giấy phép model **không** bao gồm quyền thương hiệu và hình ảnh cá nhân: tránh logo, nhân vật nổi tiếng, người thật nhận ra được.
- **3DLabTools có nhiều giấy phép trên một trang.** Chỉ lấy model mà trang của chính nó ghi CC0. Nhãn "Original" **không phải CC0**: được dùng trong game bán, nhưng cấm phát tán file gốc, nên không đưa vào repo công khai và phải hỏi người dùng trước; nhiều model loại này do AI tạo. Bỏ qua "User Upload": trang không bảo đảm người đăng có quyền.
- **Nhãn CC0 do người lạ dán không đáng tin.** Trên Sketchfab có cả nhân vật anime nổi tiếng ghi CC0. Ở đó chỉ lấy của tài khoản bảo tàng trong `museum-asset.mjs`; không thêm tài khoản cá nhân vào danh sách.
- **API 3D của Smithsonian (`3d-api.si.edu`): không dùng để xác nhận giấy phép.** Chữ `CC0` trong đó là của siêu dữ liệu và ảnh, còn file 3D ghi "All rights reserved". Lấy bản Smithsonian đăng trên Sketchfab, hoặc món có dấu CC0 trên [3d.si.edu/cc0](https://3d.si.edu/cc0).
- Không thấy giấy phép thì coi như không được dùng. Không đoán, không dựa vào chữ "free".

Mỗi model đưa vào project phải có một dòng trong `ASSETS_LICENSE.md` ở thư mục gốc:

```markdown
| File | Tên model | Tác giả / nguồn | Link | Giấy phép | Có nội dung AI | Ngày tải |
```

Cột "Có nội dung AI" lấy từ nguồn (Grab3D: trường `origin.aiContent`). Steam và một số cửa hàng bắt khai báo, nên báo cho người dùng khi có.

### Hiện CREDITS trong game

Game có dùng model, nhạc, font hay thư viện của người khác thì có nút **CREDITS** ở menu hoặc cài đặt, mở một màn hình cuộn được. Không cần hiện lúc đang chơi. Chỉ bỏ khi người dùng yêu cầu.

- Mỗi thứ một dòng: tên, tác giả, giấy phép, link nguồn. Lấy đúng từ `ASSETS_LICENSE.md`, không đoán tên tác giả; thứ nào không còn trong game thì bỏ khỏi danh sách.
- **CC BY bắt buộc:** đủ tên tác phẩm, tác giả, link nguồn, link giấy phép, và ghi "đã chỉnh sửa" nếu có sửa. Thiếu là vi phạm giấy phép.
- **CC0, Pixabay:** không bắt buộc, vẫn ghi để cảm ơn. Không viết như thể tác giả bảo trợ cho game.
- **MIT, Apache, OFL** (Rocketbox, EZ-Tree, Three.js, font): bản phát hành phải kèm toàn văn giấy phép. Đặt trong `licenses.txt` ở bản build, có link từ màn hình CREDITS; giữ nguyên chú thích `@license` trong file JavaScript.
- Chữ đưa vào màn hình bằng `textContent`, không dùng `innerHTML`; link mở tab mới với `rel="noopener"`.
- Không ghi đường dẫn trên máy, email hay thông tin riêng của người làm game nếu họ chưa đưa để công khai.
- Người dùng yêu cầu bỏ CREDITS: đổi mọi thứ CC BY sang CC0, hoặc hỏi chỗ ghi công ngoài game. Không lẳng lặng bỏ.
- Cửa hàng hỏi về nội dung do AI tạo (Steam) thì khai đúng trong biểu mẫu của họ.
- Nút phải **bấm được bằng ngón tay**; chỉ mở bằng phím tắt là chưa đạt trên điện thoại.

Danh sách nằm ở một file dữ liệu, `src/credits.js`, xuất `CREDITS`: mỗi dòng `[dùng làm gì, tên tác phẩm, tác giả, giấy phép, link]`. Thêm test này để danh sách không bao giờ lệch với hồ sơ:

```js
// file: tests/credits.test.mjs
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import { CREDITS } from '../src/credits.js'
const read = (p) => fs.readFileSync(new URL('../' + p, import.meta.url), 'utf8')
test('màn hình CREDITS khớp với ASSETS_LICENSE.md', () => {
  const urls = (t) => new Set([...t.matchAll(/https:\/\/[^\s|)\]>]+/g)].map((m) => m[0].replace(/\/$/, ''))), shown = urls(CREDITS.map((r) => r[4]).join('\n')), kept = urls(read('ASSETS_LICENSE.md'))
  for (const r of CREDITS) { assert.equal(r.length, 5); assert.ok(r.every(Boolean), r[0]); assert.match(r[4], /^https:\/\//) }
  assert.deepEqual([...kept].filter((u) => !shown.has(u)), [], 'có trong hồ sơ mà không hiện'); assert.deepEqual([...shown].filter((u) => !kept.has(u)), [], 'hiện mà không có hồ sơ')
})
test('licenses.txt có toàn văn giấy phép của mọi thư viện trong bản build', () => {
  const text = read('public/licenses.txt').replace(/\s+/g, ' ')
  for (const d of Object.keys(JSON.parse(read('package.json')).dependencies ?? {})) {
    const dir = `node_modules/${d}/`, file = fs.readdirSync(new URL('../' + dir, import.meta.url)).find((f) => /^licen[sc]e/i.test(f))
    assert.ok(file, `${d}: không thấy file giấy phép, tự tìm trên trang của thư viện`); assert.ok(text.includes(read(dir + file).replace(/\s+/g, ' ').trim()), `${d}: thiếu trong licenses.txt`)
  }
})
```

## 3. Tìm và tải tự động

Grab3D: danh mục khoảng 14 MB, tải một lần rồi lọc bằng script. **Không đọc cả file vào context.** Lưu thành `find-asset.mjs`, chạy `node find-asset.mjs "treasure chest" lightweight` (từ khóa tiếng Anh, số ít):

```js
import fs from 'node:fs';
const [query, tier] = process.argv.slice(2), dir = '.asset-cache', file = dir + '/grab3d.json';
if (!fs.existsSync(file)) {
  const res = await fetch('https://grab3d.com/api/v1/models.json');
  if (!res.ok) throw new Error('HTTP ' + res.status);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(file, await res.text());
}
const words = s => s.toLowerCase().split(/[^a-z0-9]+/).filter(Boolean), want = words(query);
const has = s => want.every(w => words(s).includes(w));
const hit = JSON.parse(fs.readFileSync(file, 'utf8')).models
  .filter(m => m.style !== 'low-poly' && (!tier || m.tier === tier) && has([m.slug, ...m.tags].join(' ')))
  .sort((a, b) => has(b.slug) - has(a.slug));
for (const m of hit.slice(0, 12)) {
  const glb = [...(m.rigged?.files ?? []), ...m.files].filter(f => f.format === 'glb').at(m.rigged ? 0 : -1);
  console.log([m.slug, m.style, m.specs.triangles + ' tam giác', m.license, 'AI: ' + m.origin.aiContent,
    m.rigged ? 'xương: ' + m.rigged.animations : 'tĩnh', glb?.url, m.page, m.media.thumbnail].join(' | '));
}
console.log(hit.length + ' kết quả');
```

**Xem dung lượng trước khi tải, với mọi nguồn.** File trên 30 MB thì không tải: chọn model khác (riêng model bảo tàng, xem dưới). Giảm lưới một model vài triệu tam giác có thể treo Blender hơn 10 phút mà hình vẫn hỏng.

Poly Haven: lưu thành `poly-haven.mjs`. `node poly-haven.mjs "mossy rock"` để tìm, `node poly-haven.mjs --get boulder_01` để tải vào `.asset-cache/ph/`; model quá nặng bị từ chối, không sửa mức chặn để lách. API bắt buộc có `User-Agent` là tên ứng dụng; không đưa tên hay email người dùng vào.

```js
import fs from 'node:fs';
import path from 'node:path';
const MAX_TRIS = 200000, MAX_MB = 30, get = process.argv[2] === '--get', arg = process.argv[get ? 3 : 2];
const load = async url => {
  const res = await fetch(url, { headers: { 'User-Agent': 'game-asset-fetch/1.0' } });
  if (!res.ok) throw new Error('HTTP ' + res.status + ' ' + url);
  return res;
};
const all = await (await load('https://api.polyhaven.com/assets?type=models')).json();
if (!get) {
  const words = s => s.toLowerCase().split(/[^a-z0-9]+/).filter(Boolean), want = words(arg);
  const hit = Object.entries(all).filter(([id, a]) => want.every(w => words([id, ...a.tags, ...a.categories].join(' ')).includes(w)));
  const ok = hit.filter(([, a]) => a.polycount <= MAX_TRIS).sort((a, b) => a[1].polycount - b[1].polycount);
  for (const [id, a] of ok.slice(0, 15)) console.log(`${id} | ${a.polycount} tam giác | https://polyhaven.com/a/${id}`);
  console.log(`${ok.length} dùng được, ${hit.length - ok.length} quá nặng (đã ẩn)`);
} else {
  if (!Object.hasOwn(all, arg)) throw new Error('Không có model ' + arg);
  const { url, size, include } = (await (await load('https://api.polyhaven.com/files/' + arg)).json()).gltf['1k'].gltf;
  const files = [[arg + '.gltf', { url, size }], ...Object.entries(include)];
  const mb = files.reduce((sum, [, f]) => sum + f.size, 0) / 1048576, tris = all[arg].polycount;
  if (tris > MAX_TRIS || mb > MAX_MB) {
    console.error(`KHÔNG TẢI ${arg}: ${tris} tam giác, ${mb.toFixed(1)} MB. Chọn model khác; cần cây thì dùng skill game-trees hoặc Grab3D.`);
    process.exit(1);
  }
  const root = path.resolve('.asset-cache/ph', arg);
  for (const [name, f] of files) {
    const to = path.resolve(root, name);
    if (!to.startsWith(root + path.sep)) throw new Error('Đường dẫn lạ: ' + name);
    fs.mkdirSync(path.dirname(to), { recursive: true });
    fs.writeFileSync(to, Buffer.from(await (await load(f.url)).arrayBuffer()));
  }
  console.log(`Đã tải ${arg}: ${tris} tam giác, ${mb.toFixed(1)} MB -> ${root}`);
}
```

Bảo tàng: lưu thành `museum-asset.mjs`. `node museum-asset.mjs model "dragon"` tìm model, `node museum-asset.mjs image "robe" China` tìm ảnh (từ khóa tiếng Anh; văn hóa `China`, `Japan`, `Korea`... có thể bỏ trống).

```js
const MUSEUMS = ['artsmia', 'clevelandart', 'Smithsonian', 'varldskulturmuseerna', 'WirtualneMuzeaMalopolski'];
const [kind, query, culture] = process.argv.slice(2), MAX_TRIS = 300000, MAX_MB = 80;
if (!['model', 'image'].includes(kind) || !query) throw new Error('Dùng: model "dragon" | image "robe" China');
const load = async (url, params) => {
  const res = await fetch(url + '?' + new URLSearchParams(params), { headers: { 'User-Agent': 'game-asset-fetch/1.0' } });
  if (!res.ok) throw new Error('HTTP ' + res.status + ' ' + url);
  return res.json();
};
if (kind === 'model') {
  const pages = await Promise.all(MUSEUMS.map(user => load('https://api.sketchfab.com/v3/search',
    { type: 'models', downloadable: true, license: 'cc0', count: 24, sort_by: '-likeCount', user, q: query })));
  const cc0 = pages.flatMap(p => p.results).filter(m => MUSEUMS.includes(m.user.username) && m.license?.label === 'CC0 Public Domain');
  const mb = m => (m.archives?.glb?.size ?? 0) / 1048576, ok = cc0.filter(m => m.faceCount <= MAX_TRIS && mb(m) <= MAX_MB);
  for (const m of ok.sort((a, b) => b.likeCount - a.likeCount).slice(0, 20))
    console.log([m.name, m.user.username, m.faceCount + ' tam giác', mb(m).toFixed(1) + ' MB', 'CC0', m.viewerUrl, m.thumbnails.images.find(i => i.width < 800)?.url].join(' | '));
  console.log(`${ok.length} dùng được, ${cc0.length - ok.length} quá nặng (đã ẩn)`);
} else {
  const { info, data } = await load('https://openaccess-api.clevelandart.org/api/artworks/',
    { q: query, cc0: 1, has_image: 1, limit: 20, ...(culture && { culture }) });
  const ok = data.filter(a => a.share_license_status === 'CC0' && a.images?.web);
  for (const a of ok) console.log([a.title, a.creation_date, 'CC0', a.images.print?.url ?? a.images.web.url, a.url].join(' | '));
  console.log(`${ok.length} / ${info.total} ảnh CC0`);
}
```

Model bảo tàng được phép tới 80 MB vì nặng ở texture 8K chứ không ở lưới: chạy `reduce.py` (mục 4) với texture 1024 rồi mới đưa vào game. Đây là bản quét hiện vật: có vết sứt, không có xương, hợp làm tượng, đồ thờ, pháp khí, không làm nhân vật chạy nhảy. Tượng thờ thì đặt ở chỗ trang trọng, không làm mục tiêu bắn phá.

- Số tam giác trong danh mục là của bản đầy đủ; bản có xương và bản `light` khác số. Đếm lại trên file đã tải rồi mới báo.
- Xem ảnh thumbnail trước khi tải và chọn theo hình, không chọn theo tên. Hình lộ mặt phẳng, viền gãy khúc thì bỏ.
- Chỉ tải file dữ liệu (`.glb`, `.gltf`, `.fbx`, ảnh). Không chạy script, add-on hay file `.exe` kèm theo.
- Kiểm tra file tải về đúng là GLB: 4 byte đầu là `glTF`. Trang lỗi 404 cũng có thể được lưu thành `.glb`.
- Thêm `.asset-cache/` vào `.gitignore`.

## 4. Tối ưu mà vẫn đẹp

| Loại | Mục tiêu cho web và mobile |
|---|---|
| Nhân vật chính | 15.000–40.000 tam giác, texture 2K |
| Nhân vật phụ | 5.000–15.000 tam giác, texture 1K |
| Đồ vật | 500–5.000 tam giác, texture 512–1K |

Nhân vật `high-detail` của Grab3D có 260.000–800.000 tam giác (bản có xương 300.000), không đưa thẳng vào game. Đồ vật `lightweight` thường 6.000–30.000, một hai cái thì được, đặt nhiều thì giảm. Model đã nằm trong mục tiêu thì để nguyên. Số trong bảng là mức nên hướng tới, không phải cớ để ra hình low-poly: thấy viền gãy khúc hay lộ mặt phẳng ở góc máy chơi thì giảm ít lại.

**Game chạy trên điện thoại: tổng model và texture tải lần đầu tối đa 8 MB** (gợi ý: nhân vật chính 2,5 MB, đồ vật 0,5 MB). Sửa file nặng nhất trước. Đồ vật nặng vì texture: dùng 512 px (tảng đá Poly Haven 5,5 MB → 0,23 MB). Nhân vật có xương nặng vì lưới: texture 1024 px mặt vẫn đẹp (13,7 → 1,4 MB ở 25.000 tam giác), muốn nhẹ nữa thì giảm tam giác. Vật dùng chung vật liệu thì dùng chung một bộ texture. Lưu thành `asset-size.mjs`, chạy `node asset-size.mjs public 8`; vượt mức thì thoát với mã 1:

```js
import fs from 'node:fs';
const [dir = 'public', max = '8'] = process.argv.slice(2), mb = n => (n / 1048576).toFixed(2) + ' MB';
const files = fs.readdirSync(dir, { recursive: true }).map(String)
  .filter(f => /\.(glb|gltf|bin|fbx|png|jpe?g|webp|ktx2|hdr|exr)$/i.test(f))
  .map(f => [fs.statSync(dir + '/' + f).size, f]).sort((a, b) => b[0] - a[0]);
const total = files.reduce((sum, [size]) => sum + size, 0), over = total > max * 1048576;
for (const [size, f] of files.slice(0, 10)) console.log(mb(size), f);
console.log(`${over ? 'VƯỢT' : 'Đạt'}: ${mb(total)} / ${max} MB, ${files.length} file`);
process.exitCode = over ? 1 : 0;
```

**Phải hàn đỉnh trước khi giảm lưới** (`remove_doubles`). glTF tách đỉnh ở đường nối UV; giảm lưới mà không hàn thì mặt bị nứt. Chỉ dùng `merge_vertices=True` lúc import là chưa đủ: có model vẫn nứt. Chạy `blender -b --factory-startup -P reduce.py -- vao.glb ra.glb 20000 1024` (số cuối là cạnh texture lớn nhất; không có `blender` trên PATH thì lấy đường dẫn đầy đủ từ `pxh tools`):

```python
import bpy, bmesh, sys
src, dst, target, *rest = sys.argv[sys.argv.index("--") + 1:]
max_px = int(rest[0]) if rest else 1024
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src, merge_vertices=True)
meshes = [o for o in bpy.context.scene.objects if o.type == "MESH" and not o.name.startswith("Icosphere")]
if any(o.data.shape_keys for o in meshes):
    sys.exit("Model có biểu cảm mặt (shape key): không giảm lưới bằng cách này")
total = sum(len(p.vertices) - 2 for o in meshes for p in o.data.polygons)
for o in meshes:
    if total <= int(target):
        break
    bm = bmesh.new()
    bm.from_mesh(o.data)
    before = len(bm.verts)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0001 / max(o.matrix_world.to_scale()))
    print("Hàn đỉnh:", before, "->", len(bm.verts), "| cạnh hở:", sum(e.is_boundary for e in bm.edges))
    bm.to_mesh(o.data)
    bm.free()
    bpy.context.view_layer.objects.active = o
    mod = o.modifiers.new("Reduce", "DECIMATE")
    mod.ratio = int(target) / total
    bpy.ops.object.modifier_move_to_index(modifier=mod.name, index=0)
    bpy.ops.object.modifier_apply(modifier=mod.name)
for img in bpy.data.images:
    w, h = img.size
    if max(w, h) > max_px:
        img.scale(max(1, w * max_px // max(w, h)), max(1, h * max_px // max(w, h)))
        print("Texture:", img.name, w, "x", h, "->", *img.size)
bpy.ops.export_scene.gltf(filepath=dst, export_format="GLB", export_image_format="WEBP")
```

Đã đo trên hai nhân vật Grab3D, đủ xương và hoạt ảnh: `kunoichi` 300.000 → 20.000 tam giác (14,8 → 2,0 MB) mặt còn đẹp; `woman` 242.000 → 25.000 không nứt nhưng lem nhẹ ở lông mày, 40.000 thì sạch. Mỗi model chịu giảm khác nhau: render cận mặt, xấu thì tăng số tam giác. Vết rách có sẵn trong model gốc thì đổi model khác.

## 5. Nghiệm thu

1. Render cận mặt và toàn thân **trước và sau** khi tối ưu, mở ảnh ra xem: không nứt, không thủng, không mất texture.
2. Đúng tỉ lệ (người khoảng 1,5–1,9 m), chân chạm đất, quay đúng hướng của game.
3. Nhân vật: chạy thử từng hoạt ảnh. Đa số nhân vật Grab3D chỉ có `walk` và `run`, không có `idle` và không cử động được mặt; cần mặt cử động thì dùng Rocketbox.
4. Game điện thoại: `asset-size.mjs` báo Đạt, và khung nặng nhất không quá 300 nghìn tam giác (`frame-budget.js` trong `h5-performance`).
5. Nhà tự dựng hoặc tự ghép: mái chạm tường, hai đầu có tường tam giác, không nhìn xuyên thấy trời. Kiểm bằng `check-house.py` trong `blender-pipeline`.
6. Mọi model trong project đều có dòng trong `ASSETS_LICENSE.md`.
7. Kiểm tra trong game thật theo `threejs-visual-qa` và `h5-performance`.
