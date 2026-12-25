---
name: game-trees
description: >-
  Làm cây và bụi tả thực mà nhẹ cho game Three.js: sinh cây có vỏ và lá thật ra GLB 1.000-4.000 tam giác, rải thành rừng, không low-poly. Dùng khi cảnh cần cây, bụi, rừng, công viên.
---

# Cây tả thực, nhẹ

Kho miễn phí hầu như không có cây sống tả thực đủ nhẹ: cây Poly Haven nặng tới 17 triệu tam giác, giảm lưới thì trụi lá. Cách làm ở đây: thân có vỏ thật, tán là các tấm ảnh lá trong suốt. Đã đo: 77 cây và 16 bụi hết 260 nghìn tam giác mỗi khung, **gồm cả bóng đổ**.

- Cảnh **tả thực**: dùng skill này. Cảnh **hoạt hình**: lấy cây `stylized` ở Grab3D theo `free-3d-assets`. Không trộn hai loại.
- Không ghép khối cầu, nón làm cây.

## 1. Sinh cây

Bộ sinh là [EZ-Tree](https://github.com/dgreenheck/ez-tree) (MIT; ảnh vỏ cây CC0 từ Poly Haven và TextureCan). Chỉ dùng lúc làm game, **không import vào game** vì nặng 4 MB. Cài làm công cụ, rồi lưu script dưới thành `tools/make-tree.mjs`:

```bash
npm i -D --ignore-scripts @dgreenheck/ez-tree@1.1.0
node tools/make-tree.mjs "Oak Medium" public/models/oak.glb 9 2500
```

Tham số: mẫu cây, file ra, chiều cao (m), số tam giác tối đa, seed (đổi seed ra cây dáng khác). Mẫu: `Ash`, `Aspen` (lá vàng), `Oak`, `Pine` kèm `Small`, `Medium`, `Large`; `Bush 1`, `Bush 2`, `Bush 3`.

| Dùng cho | Tam giác | Ghi chú |
|---|---|---|
| Cây gần người chơi | 2.500 (cần nhìn kỹ: 4.000) | Có đổ bóng |
| Cây xa hơn 30 m | 1.000 | Không đổ bóng |
| Bụi, `Bush 1`, cao 1-1,5 m | 1.500 | |

Mỗi file khoảng 0,7 MB, gần hết là ảnh. Game điện thoại nên dùng 2-3 loài.

```js
// file: make-tree.mjs
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
// Thư viện nạp texture ngay khi import; Node không có DOM nên cho nó một thẻ ảnh rỗng.
globalThis.document ??= { createElementNS: () => ({ addEventListener() {}, removeEventListener() {} }) };
const { Tree, TreePreset } = await import('@dgreenheck/ez-tree');
const [preset, out, height = '8', maxTris = '4000', seed] = process.argv.slice(2);
if (!TreePreset[preset] || !out) throw new Error('Mẫu cây: ' + Object.keys(TreePreset).join(', '));
const tree = new Tree(), o = tree.options;
o.copy(TreePreset[preset]);
if (seed) o.seed = Number(seed);
for (const l of [0, 1, 2, 3]) { // thân giữ tròn, cành phụ nhỏ nên ít cạnh
  o.branch.segments[l] = l ? Math.min(o.branch.segments[l], l > 1 ? 3 : 4) : Math.max(8, o.branch.segments[0]);
  o.branch.sections[l] = Math.min(o.branch.sections[l], [8, 4, 3, 2][l]);
}
tree.generate();
const bark = tree.branchesMesh.geometry, leaf = tree.leavesMesh.geometry;
const top = Math.max(...bark.attributes.position.array.filter((_, i) => i % 3 === 1)), k = height / top;
// Cành sinh từ to đến nhỏ: thân cành quá nửa ngân sách thì bỏ các cành nhỏ nhất ở cuối, lá sẽ che chỗ đó.
const wood = bark.index.array.slice(0, Math.floor(maxTris / 2) * 3);
// Bớt lá, phóng to lá còn lại để tán vẫn dày.
const per = o.leaves.billboard === 'double' ? 8 : 4, total = leaf.attributes.position.count / per;
const keep = Math.min(total, Math.max(60, Math.floor((maxTris - wood.length / 3) / (per / 2))));
const grow = Math.min(3, Math.sqrt(total / keep)), P = leaf.attributes.position, U = leaf.attributes.uv;
const pos = [], uv = [], idx = [], mid = [0, 0, 0];
for (let n = 0; n < keep; n++) {
  const s = Math.floor(n * total / keep) * per, base = pos.length / 3;
  const c = [0, 1, 2].map(a => (P.array[(s + 1) * 3 + a] + P.array[(s + 2) * 3 + a]) / 2); // cuống lá
  for (let v = s; v < s + per; v++) {
    for (const a of [0, 1, 2]) pos.push((c[a] + (P.array[v * 3 + a] - c[a]) * grow) * k);
    uv.push(U.getX(v), 1 - U.getY(v));
  }
  c.forEach((x, a) => { mid[a] += x * k / keep; });
}
const nor = pos.map(() => 0); // pháp tuyến tỏa ra từ giữa tán: ánh sáng mềm, không lộ từng tấm lá
for (let i = 0; i < pos.length; i += 3) {
  const d = [pos[i] - mid[0], (pos[i + 1] - mid[1]) * 0.6 + height * 0.12, pos[i + 2] - mid[2]], len = Math.hypot(...d) || 1;
  d.forEach((x, a) => { nor[i + a] = x / len; });
}
for (let b = 0; b < pos.length / 3; b += 4) { // xoay mặt trước ra ngoài tán, nếu không nửa số lá bị đen
  const [e, f] = [1, 2].map(j => [0, 1, 2].map(a => pos[(b + j) * 3 + a] - pos[b * 3 + a])), n = b * 3;
  const out = (e[1] * f[2] - e[2] * f[1]) * nor[n] + (e[2] * f[0] - e[0] * f[2]) * nor[n + 1] + (e[0] * f[1] - e[1] * f[0]) * nor[n + 2] > 0;
  idx.push(...(out ? [0, 1, 2, 0, 2, 3] : [0, 2, 1, 0, 3, 2]).map(i => b + i));
}
const rep = [o.bark.textureScale.x, 1 / o.bark.textureScale.y], tint = hex => [16, 8, 0].map(b => ((hex >> b & 255) / 255) ** 2.2);
const parts = [
  { pos: bark.attributes.position.array.map(x => x * k), nor: bark.attributes.normal.array, uv: bark.attributes.uv.array.map((x, i) => i % 2 ? 1 - x * rep[1] : x * rep[0]), idx: wood },
  { pos, nor, uv, idx },
];
const chunks = [], views = [], accessors = [];
let size = 0;
const view = (buf, extra) => {
  views.push({ buffer: 0, byteOffset: size, byteLength: buf.length, ...extra });
  const pad = Buffer.alloc((4 - buf.length % 4) % 4);
  chunks.push(buf, pad); size += buf.length + pad.length;
  return views.length - 1;
};
const accessor = (data, type, n) => {
  const index = type === 'SCALAR', arr = index ? new Uint32Array(data) : new Float32Array(data), range = {};
  if (type === 'VEC3' && n) for (const [key, f] of [['min', Math.min], ['max', Math.max]]) range[key] = [0, 1, 2].map(a => { let r = arr[a]; for (let i = a; i < arr.length; i += 3) r = f(r, arr[i]); return r; });
  accessors.push({ bufferView: view(Buffer.from(arr.buffer), { target: index ? 34963 : 34962 }), componentType: index ? 5125 : 5126, count: arr.length / { SCALAR: 1, VEC2: 2, VEC3: 3 }[type], type, ...range });
  return accessors.length - 1;
};
const meshes = parts.map((p, material) => ({ name: ['than', 'la'][material], primitives: [{ material, indices: accessor(p.idx, 'SCALAR'), attributes: { POSITION: accessor(p.pos, 'VEC3', true), NORMAL: accessor(p.nor, 'VEC3'), TEXCOORD_0: accessor(p.uv, 'VEC2') } }] }));
const dir = fileURLToPath(new URL('../src/lib/assets/', import.meta.resolve('@dgreenheck/ez-tree')));
const files = [`bark/${o.bark.type}_color_1k.jpg`, `bark/${o.bark.type}_normal_1k.jpg`, `leaves/${o.leaves.type}_color.png`];
const images = files.map(f => ({ bufferView: view(fs.readFileSync(dir + f)), mimeType: f.endsWith('png') ? 'image/png' : 'image/jpeg' }));
const pbr = (index, color) => ({ baseColorTexture: { index }, baseColorFactor: [...tint(color), 1], metallicFactor: 0, roughnessFactor: 0.9 });
let json = JSON.stringify({
  asset: { version: '2.0', generator: 'ez-tree (MIT)' }, scene: 0, scenes: [{ nodes: [0, 1] }],
  nodes: meshes.map((m, mesh) => ({ name: m.name, mesh })), meshes, accessors, bufferViews: views, buffers: [{ byteLength: size }],
  images, textures: images.map((_, source) => ({ source, sampler: 0 })), samplers: [{ magFilter: 9729, minFilter: 9987, wrapS: 10497, wrapT: 10497 }],
  materials: [
    { name: 'than', pbrMetallicRoughness: pbr(0, o.bark.tint), normalTexture: { index: 1 } },
    { name: 'la', pbrMetallicRoughness: pbr(2, o.leaves.tint), alphaMode: 'MASK', alphaCutoff: 0.35, doubleSided: true },
  ],
});
json = Buffer.from(json); json = Buffer.concat([json, Buffer.alloc((4 - json.length % 4) % 4, 32)]);
const head = (len, type) => { const b = Buffer.alloc(8); b.writeUInt32LE(len, 0); b.writeUInt32LE(type, 4); return b; };
const body = Buffer.concat([head(json.length, 0x4E4F534A), json, head(size, 0x004E4942), ...chunks]);
const magic = Buffer.alloc(12); magic.write('glTF'); magic.writeUInt32LE(2, 4); magic.writeUInt32LE(12 + body.length, 8);
fs.writeFileSync(out, Buffer.concat([magic, body]));
console.log(`${out}: ${preset}, cao ${height} m, ${wood.length / 3 + idx.length / 3} tam giác (thân ${wood.length / 3}), ${((12 + body.length) / 1048576).toFixed(2)} MB`);
```

## 2. Rải thành rừng

```js
// file: plant.js
import * as THREE from 'three'
/** Rải một cây (GLB từ make-tree.mjs) theo danh sách Matrix4. `shadow` = false cho nhóm cây ở xa. */
export function plant(gltf, matrices, shadow = true) {
  const group = new THREE.Group()
  gltf.scene.traverse((o) => {
    if (!o.isMesh) return
    if (o.material.side === THREE.DoubleSide) o.material.onBeforeCompile = (s) => {
      // Three.js đảo pháp tuyến ở mặt sau tấm lá, làm nhiều mảng lá đen kịt.
      s.fragmentShader = s.fragmentShader.replace('#include <normal_fragment_begin>',
        THREE.ShaderChunk.normal_fragment_begin.replace('gl_FrontFacing ? 1.0 : - 1.0', '1.0'))
    }
    const mesh = new THREE.InstancedMesh(o.geometry, o.material, matrices.length)
    matrices.forEach((m, i) => mesh.setMatrixAt(i, m))
    mesh.castShadow = shadow
    mesh.receiveShadow = true
    group.add(mesh)
  })
  return group
}
```

- Vị trí lấy từ bộ số ngẫu nhiên có seed, xoay ngẫu nhiên, cỡ 0,8-1,25. Chừa lối đi và chỗ xuất phát.
- Hai lớp: khoảng 25-30 cây gần, 40-50 cây xa cộng sương mù. Rừng dày là nhờ lớp xa, không cần thêm cây gần.
- Mặt đất cần texture thật (Poly Haven `forest_ground_04`, 1K) và vài bụi, đá; nền một màu làm cây đẹp cũng thành giả.
- Bật `antialias`. Lá bị răng cưa thì đặt `material.alphaToCoverage = true`.

## 3. Nghiệm thu

1. Chụp ở góc máy chơi và mở ảnh ra xem: tán dày, không có mảng lá đen, gốc cây chạm đất.
2. Đo khung nặng nhất bằng `frame-budget.js` trong `h5-performance`. Vượt mức thì bớt cây gần có bóng trước.
3. Thêm dòng vào `ASSETS_LICENSE.md`: EZ-Tree, Daniel Greenheck, MIT, không có nội dung AI.
