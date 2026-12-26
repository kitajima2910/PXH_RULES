---
name: threejs-visual-qa
description: >-
  Visual QA engineer for Three.js 3D scenes: mandatory rendering, screenshot inspection, lighting/shadow/material critique, and WebGL error checks. Load for 3D visual verification.
---

# Three.js Visual QA

## Core Rule (Non-Negotiable)
- **Không bao giờ tuyên bố kiểm tra hình ảnh thành công nếu chưa render và quan sát kết quả thực tế.**
- Nếu môi trường thiếu `browser_qa` (Playwright/headless browser), phải phân loại `Partially Verified` hoặc `Not Verified` và nêu rõ giới hạn.

## Workflow: `Analyze → Implement → Render → Inspect → Critique → Improve`
1. **Render**: Chạy app/scene thực tế và chụp screenshot ở các góc camera chính (hero shot, close-up material/face, shadow contact, mobile viewport).
2. **Inspect**: Kiểm tra WebGL console errors/warnings, shader compile errors, z-fighting, normal flip, shadow acne/peter-panning, overexposed bloom và tone mapping.
   **Có chỗ nào trông low-poly thì KHÔNG đạt**: viền gãy khúc, lộ từng mặt phẳng, khối cơ bản còn sót hoặc chỉ được bo tròn (người ghép từ khối bầu dục, cây là nón mịn), mảng màu phẳng không chi tiết. Xem ở đúng góc máy chơi và một ảnh gần nhân vật.
   Chạy thêm `smooth-check.mjs` bên dưới cho mọi model trước khi nhìn bằng mắt.
3. **Critique & Improve**: Đánh giá độ sắc nét anime 3D cinematic, tách lớp foreground/background, rim light và độ đọc silhouette; lặp lại vòng cải tiến nếu chưa đạt.

## Máy tìm mặt gãy khúc

Đo tỉ lệ cạnh hiện ra thành góc gãy: hai mặt cạnh nhau gặp nhau ở góc thoải mà mỗi mặt lại tô như một tấm phẳng. Cần `three` và `@gltf-transform/core`, `@gltf-transform/extensions`; model nén Draco hoặc Meshopt thì kiểm bản trước khi nén. Chạy `node tools/smooth-check.mjs public/models`, mã thoát 1 khi có file không đạt.

```js
// file: smooth-check.mjs
import { readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { NodeIO } from '@gltf-transform/core'
import { ALL_EXTENSIONS } from '@gltf-transform/extensions'
import { BufferAttribute, BufferGeometry, Vector3 } from 'three'

/** share: phần cạnh thoải nhìn thấy thành mặt phẳng gãy, 0 là mịn hết. Dùng được cho hình dựng bằng mã trong test. */
export function facets(geometry) {
  const g = geometry.index ? geometry.toNonIndexed() : geometry, p = g.attributes.position, n = g.attributes.normal, edges = new Map()
  if (!n) return { seen: 1, share: 1 } // không có normal: Three.js tô phẳng
  g.computeBoundingBox()
  const grid = 1e5 / Math.max(1e-9, g.boundingBox.getSize(new Vector3()).length()), at = (a, i) => new Vector3().fromBufferAttribute(a, i), id = (v) => `${Math.round(v.x * grid)},${Math.round(v.y * grid)},${Math.round(v.z * grid)}`
  let seen = 0, bad = 0
  for (let t = 0; t < p.count; t += 3) {
    const v = [0, 1, 2].map((k) => at(p, t + k)), m = [0, 1, 2].map((k) => at(n, t + k)), face = v[1].clone().sub(v[0]).cross(v[2].clone().sub(v[0])).multiplyScalar(grid * grid)
    if (face.length() < 1e-6) continue
    face.normalize()
    const flat = m.every((x) => x.angleTo(face) < 0.02)
    for (let k = 0; k < 3; k++) {
      const j = (k + 1) % 3, a = id(v[k]), b = id(v[j])
      if (a === b) continue
      const flip = a > b, key = flip ? b + '|' + a : a + '|' + b, mine = { face, flat, ends: flip ? [m[j], m[k]] : [m[k], m[j]] }, other = edges.get(key)
      if (!other) { edges.set(key, mine); continue }
      const bend = face.angleTo(other.face) * 180 / Math.PI
      if (bend < 4 || bend > 60) continue // phẳng, hoặc là góc cạnh thật
      seen++
      if (flat && other.flat && mine.ends.some((x, i) => x.angleTo(other.ends[i]) > 0.06)) bad++
    }
  }
  return { seen, share: seen ? bad / seen : 0 }
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const from = process.argv[2] ?? 'public/models', files = statSync(from).isDirectory() ? readdirSync(from, { recursive: true }).map((f) => join(from, String(f))).filter((f) => /\.gl(b|tf)$/i.test(f)) : [from], io = new NodeIO().registerExtensions(ALL_EXTENSIONS)
  for (const f of files) {
    let seen = 0, bad = 0
    try {
      for (const mesh of (await io.read(f)).getRoot().listMeshes()) for (const p of mesh.listPrimitives()) {
        if (p.getMode() !== 4) continue
        const g = new BufferGeometry(), pos = p.getAttribute('POSITION'), nor = p.getAttribute('NORMAL'), all = (a) => { const o = new Float32Array(a.getCount() * 3), e = []; for (let i = 0; i < a.getCount(); i++) { a.getElement(i, e); o.set(e, i * 3) } return new BufferAttribute(o, 3) }
        g.setAttribute('position', all(pos))
        if (nor) g.setAttribute('normal', all(nor))
        if (p.getIndices()) g.setIndex([...p.getIndices().getArray()])
        const r = facets(g)
        seen += r.seen; bad += r.seen * r.share
      }
    } catch (e) { console.log(`KHÔNG ĐỌC ĐƯỢC ${f}: ${e.message}`); process.exitCode = 1; continue }
    const share = seen ? bad / seen : 0, fail = share > 0.05
    if (fail) process.exitCode = 1
    console.log(`${fail ? 'GÃY KHÚC' : 'Mịn'} ${f}: ${(share * 100).toFixed(1)}% trong ${seen} cạnh thoải`)
  }
  if (!files.length) { console.log('Không có model nào trong ' + from); process.exitCode = 1 }
}
```

**"Mịn" chưa phải là đạt.** Script không thấy ba kiểu low-poly còn lại: viền ngoài thưa khúc, khối cơ bản bo tròn ghép lại, màu phẳng không chi tiết. Ba kiểu đó phải mở ảnh ra xem.
