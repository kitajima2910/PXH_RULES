---
name: character-outfits
description: >-
  Nhân vật 3D thay quần áo trong Three.js: mặc và cởi từng món dùng chung bộ xương, da không lòi qua áo, váy và áo dài rủ như vải và không xuyên chân, phối đồ ngẫu nhiên theo phong cách, khóa món, mã bộ đồ, tủ đồ có ảnh. Dùng khi làm tủ đồ, tạo nhân vật, đổi trang phục, hoặc sửa quần áo xuyên người.
---

# Nhân vật thay đồ

Mỗi món là một file GLB có xương, dựng trên **cùng một thân ở cùng một tư thế gốc**. Đừng làm mỗi bộ một nhân vật trọn vẹn: 10 áo x 10 quần thành 100 file. Tìm model: `free-3d-assets`; sửa trong Blender: `blender-pipeline`; động tác: `character-animation`.

**Chuẩn bị món đồ trong Blender:**

1. Gắn vào bộ xương của thân, chép trọng số từ da sang vải (Data Transfer, Nearest Face Interpolated). Lỗi áo xuyên vai hầu hết do vải bám xương ngực còn da bám xương tay.
2. Món may cho vóc khác thì chỉnh lưới theo thân trước; đổi tên xương không đủ.
3. Xuất riêng từng món, giữ đủ bộ xương, không kèm thân.
4. Màu loang ra ngoài mép mảnh vải ít nhất 4 điểm ảnh, nếu không đường may có chấm hở khi nhìn xa.

## 1. Mặc và cởi

```js
// file: wear.js
import * as THREE from 'three'
const plain = (n) => n.replace(/^(mixamorig\d*:?|DEF-|ORG-|J_Bip_)/i, '').replace(/[^a-z0-9]/gi, '').toLowerCase()

/** Mặc một món (GLB có xương) lên thân: các lưới của món dùng chung xương với thân nên cử động theo, không cần AnimationMixer riêng. Trả các lưới đã gắn; cởi bằng `takeOff`. */
export function wear(garment, body) {
  const own = new Map(body.skeleton.bones.map((b, i) => [plain(b.name), i])), worn = [], extra = []; garment.updateMatrixWorld(true)
  const meshes = []; garment.traverse((o) => { if (o.isSkinnedMesh) meshes.push(o) }); if (!meshes.length) throw Error('món đồ không có lưới gắn xương')
  for (const m of meshes) {
    let far = 0
    const bones = m.skeleton.bones.map((b, i) => {
      const k = own.get(plain(b.name))
      if (k !== undefined) { // cùng tên mà tư thế gốc khác chỗ: món may cho vóc khác, mặc vào sẽ lệch
        const p = new THREE.Vector3().setFromMatrixPosition(m.skeleton.boneInverses[i].clone().invert()), q = new THREE.Vector3().setFromMatrixPosition(body.skeleton.boneInverses[k].clone().invert()); far = Math.max(far, p.distanceTo(q)); return body.skeleton.bones[k]
      }
      let up = b.parent; while (up && !own.has(plain(up.name))) up = up.parent // xương chỉ món này có (tà áo, dây): theo xương cha gần nhất
      if (!up) throw Error(`xương "${b.name}" của món không có chỗ gắn trên thân`)
      if (b.parent === up) { body.skeleton.bones[own.get(plain(up.name))].add(b); extra.push(b) }
      return b
    })
    if (far > 0.02) console.warn(`${m.name}: khớp lệch ${(far * 100).toFixed(0)} cm so với thân, cần chỉnh món cho đúng vóc`)
    body.parent.add(m); m.position.copy(body.position); m.quaternion.copy(body.quaternion); m.scale.copy(body.scale)
    m.bind(new THREE.Skeleton(bones, m.skeleton.boneInverses), m.bindMatrix); m.frustumCulled = false; worn.push(m)
  }
  worn.extra = extra; return worn
}
export function takeOff(worn) { for (const m of worn) { m.removeFromParent(); m.skeleton.dispose() } for (const b of worn.extra) b.removeFromParent() }
```

Cảnh báo "khớp lệch … cm" nghĩa là món may cho vóc khác. Dưới 2 cm thì bỏ qua được; hơn thì về bước 2 ở trên. Đo trên nhân vật thật: lệch 8 cm còn 2% da lòi sau khi thu da, lệch 21-28 cm thì 12-33%, tức là hỏng.

## 2. Da không lòi qua áo

```js
// file: tuck.js
import * as THREE from 'three'
const REACH = 0.08, CELL = 0.04, key = (x, y, z) => `${x},${y},${z}`, cell = (v) => Math.floor(v / CELL)

/** Tam giác vải xếp vào ô lưới, để hỏi nhanh: tia từ điểm `o` theo hướng `d` có chạm vải trong 8 cm không. */
function clothGrid(cloths, size) {
  const tris = [], grid = new Map()
  for (const { geometry: g } of cloths) {
    const p = g.attributes.position, n = g.index?.count ?? p.count, id = (i) => g.index?.getX(i) ?? i
    for (let i = 0; i < n; i += 3) tris.push([0, 1, 2].map((k) => new THREE.Vector3().fromBufferAttribute(p, id(i + k)).divideScalar(size)))
  }
  tris.forEach((t, n) => {
    const box = new THREE.Box3().setFromPoints(t)
    for (let x = cell(box.min.x); x <= cell(box.max.x); x++) for (let y = cell(box.min.y); y <= cell(box.max.y); y++) for (let z = cell(box.min.z); z <= cell(box.max.z); z++) { const k = key(x, y, z); grid.has(k) ? grid.get(k).push(n) : grid.set(k, [n]) }
  })
  const ray = new THREE.Ray(), hit = new THREE.Vector3()
  return (o, d) => {
    ray.set(o, d); const seen = new Set()
    for (let s = 0; s <= REACH; s += CELL / 2) for (const n of grid.get(key(cell(o.x + d.x * s), cell(o.y + d.y * s), cell(o.z + d.z * s))) ?? []) {
      if (seen.has(n)) continue; seen.add(n)
      if (ray.intersectTriangle(...tris[n], false, hit) && hit.distanceTo(o) <= REACH) return true
    }
    return false
  }
}
/**
 * Da nằm dưới quần áo thu vào trong, để không lòi ra khi nhân vật cử động. Không xóa tam giác nào nên nhìn từ gấu áo hay cổ áo không thấy rỗng.
 * skin: SkinnedMesh của da; cloths: các SkinnedMesh đang mặc, cùng tư thế gốc. Gọi lại mỗi khi đổi đồ; `[]` để trả da về như cũ. Trả số đỉnh đã thu.
 */
export function tuck(skin, cloths, { amount = 0.25 } = {}) {
  // Các phần của một file GLB hay dùng chung bộ đỉnh: tách riêng, nếu không áo cũng bị thu theo da.
  if (!skin.geometry.userData.rest) skin.geometry = skin.geometry.clone()
  const g = skin.geometry, P = g.attributes.position, N = g.attributes.normal, { skinIndex: J, skinWeight: W } = g.attributes; if (P.isInterleavedBufferAttribute) throw Error('đỉnh đang xen kẽ: chạy `deinterleaveGeometry` của BufferGeometryUtils trước')
  const rest = (g.userData.rest ??= P.array.slice()); P.array.set(rest); P.needsUpdate = true; if (!cloths.length) return 0
  const { bones, boneInverses } = skin.skeleton, at = boneInverses.map((m) => new THREE.Vector3().setFromMatrixPosition(m.clone().invert())), order = new Map(bones.map((b, i) => [b, i]))
  const end = bones.map((b, i) => { const c = b.children.filter((x) => order.has(x)).map((x) => at[order.get(x)]); return c.length ? c.reduce((s, p) => s.add(p), new THREE.Vector3()).divideScalar(c.length) : at[i] })
  const box = new THREE.Box3().setFromPoints(at), size = (box.max.y - box.min.y) / 1.5 || 1 // mọi khoảng cách tính theo người cao khoảng 1,6 m
  // Đỉnh cùng chỗ (đường may, ranh giới vật liệu) tính là một, nếu không da rách ở đó.
  const same = new Map(), place = Array.from({ length: P.count }, (_, v) => { const k = [0, 1, 2].map((c) => Math.round((rest[v * 3 + c] / size) * 2e4)).join(); if (!same.has(k)) same.set(k, same.size); return same.get(k) })
  const normal = Array.from({ length: same.size }, () => new THREE.Vector3()), first = [], used = new Set(g.index?.array ?? place.keys()), n = new THREE.Vector3()
  for (const v of used) { normal[place[v]].add(n.fromBufferAttribute(N, v)); first[place[v]] ??= v }
  const blocked = clothGrid(cloths, size), move = new Map(), o = new THREE.Vector3(), s = new THREE.Vector3(), t = new THREE.Vector3(), d = new THREE.Vector3()
  first.forEach((v, i) => {
    const a = normal[i].normalize(); o.fromArray(rest, v * 3).divideScalar(size).addScaledVector(a, -0.004); if (!blocked(o, a)) return
    // Thêm tám tia chéo: gần cổ, gấu, ống tay sẽ có tia thoát ra, da ở đó còn nhìn thấy nên để yên.
    s.crossVectors(a, Math.abs(a.y) < 0.9 ? d.set(0, 1, 0) : d.set(1, 0, 0)).normalize(); t.crossVectors(a, s); let free = 0
    for (let k = 0; k < 8 && free < 3; k++) { const q = (k * Math.PI) / 4; if (!blocked(o, d.copy(a).multiplyScalar(0.643).addScaledVector(s, Math.cos(q) * 0.766).addScaledVector(t, Math.sin(q) * 0.766))) free++ }
    if (free < 3) move.set(i, amount * (1 - free / 4))
  })
  let count = 0; const p = new THREE.Vector3(), axis = new THREE.Vector3(), dir = new THREE.Vector3()
  for (const v of used) {
    const k = move.get(place[v]); if (!k) continue; p.fromArray(rest, v * 3); axis.set(0, 0, 0); let all = 0
    for (let c = 0; c < 4; c++) { const w = W.getComponent(v, c), b = J.getComponent(v, c); if (!w) continue; all += w; dir.subVectors(end[b], at[b]); const l = dir.lengthSq(), u = l ? THREE.MathUtils.clamp(d.subVectors(p, at[b]).dot(dir) / l, 0, 1) : 0; axis.addScaledVector(at[b], w).addScaledVector(dir, w * u) }
    // Lùi theo pháp tuyến, sâu theo độ dày của tay chân tính tới trục xương: chỗ mảnh lùi ít nên không lộn ngược.
    axis.divideScalar(all || 1).sub(p); axis.copy(normal[place[v]]).multiplyScalar(-Math.min(axis.length() * k, 0.02 * size))
    p.add(axis).toArray(P.array, v * 3); count++
  }
  return count
}
```

```js
const worn = [...wear(shirt.scene, body), ...wear(pants.scene, body)]
for (const s of skins) tuck(s, worn) // mỗi lần đổi đồ; khoảng 0,1 giây, chạy sau khi hiện màn hình chờ
```

- **Thu vào, không cắt bỏ:** cắt da thì nhìn từ gấu áo lên thấy rỗng, và rách ở mép.
- Tay áo, ống quần, cổ áo tự được chừa lại vì da ở đó còn nhìn thấy.
- Mặc nhiều lớp: gọi thêm `tuck(shirtMesh, jacketMeshes)` cho lớp trong.
- Giày kín: thu cả bàn chân. Quần dài phải phủ cổ giày, kể cả lúc cổ chân gập.
- Đồ vốn đã khít thì việc này không giúp gì, đôi khi tệ hơn một chút. **Đo trước và sau, giữ bản ít lòi hơn:**

```js
// file: tools/check-clothes.mjs
// Đo da lòi ra khỏi quần áo trong từng động tác. Hàm thuần, gọi từ test: { worst, clip, time, share }.
import * as THREE from 'three'
/** pairs: từ `coverPairs` lúc nhân vật ở tư thế gốc. Đếm đỉnh da vượt ra ngoài mặt vải hơn `over` mét. */
export function measure(root, clips, pairs, { frames = 12, over = 0.002 } = {}) {
  const mixer = new THREE.AnimationMixer(root), p = new THREE.Vector3(), tri = [0, 1, 2].map(() => new THREE.Vector3()), plane = new THREE.Plane(), out = { worst: 0, clip: '', time: 0, share: 0 }; let all = 0, n = 0
  for (const clip of clips) {
    mixer.stopAllAction(); mixer.clipAction(clip).play()
    for (let f = 0; f < frames; f++) {
      const time = (clip.duration * f) / frames; mixer.setTime(time); root.updateMatrixWorld(true); let bad = 0
      for (const { skin, v, cloth, t } of pairs) { t.forEach((i, k) => cloth.localToWorld(cloth.getVertexPosition(i, tri[k]))); plane.setFromCoplanarPoints(...tri); if (plane.distanceToPoint(skin.localToWorld(skin.getVertexPosition(v, p))) > over) bad++ }
      const s = bad / pairs.length; all += s; n++; if (s > out.worst) Object.assign(out, { worst: s, clip: clip.name, time })
    }
  }
  mixer.stopAllAction(); out.share = all / n; return out
}
/** Mỗi đỉnh da bị che đi với tam giác vải ngay trên nó. step: lấy một trong mấy đỉnh. */
export function coverPairs(skin, cloths, { step = 5, reach = 0.04 } = {}) {
  const pairs = [], ray = new THREE.Raycaster(), p = new THREE.Vector3(), n = new THREE.Vector3(), used = [...new Set(skin.geometry.index.array)], N = skin.geometry.attributes.normal, P = skin.geometry.userData.rest ?? skin.geometry.attributes.position.array
  const tris = cloths.flatMap((cloth) => { const { index, position } = { index: cloth.geometry.index, position: cloth.geometry.attributes.position }; return Array.from({ length: index.count / 3 }, (_, i) => { const t = [0, 1, 2].map((k) => index.getX(i * 3 + k)), v = t.map((k) => new THREE.Vector3().fromBufferAttribute(position, k)); return { cloth, t, v, box: new THREE.Box3().setFromPoints(v).expandByScalar(reach) } }) })
  const hit = new THREE.Vector3()
  for (let i = 0; i < used.length; i += step) {
    const v = used[i]; p.fromArray(P, v * 3); n.fromBufferAttribute(N, v); ray.ray.set(p, n); let best = null, far = reach
    for (const t of tris) if (t.box.containsPoint(p) && ray.ray.intersectTriangle(...t.v, false, hit)) { const d = hit.distanceTo(p), out = new THREE.Triangle(...t.v).getNormal(new THREE.Vector3()).dot(n) > 0; if (d < far && out) { far = d; best = t } }
    if (best) pairs.push({ skin, v, cloth: best.cloth, t: best.t })
  }
  return pairs
}
```

```js
const pairs = skins.flatMap((s) => coverPairs(s, worn)) // lúc nhân vật ở tư thế gốc
const before = measure(root, clips, pairs); skins.forEach((s) => tuck(s, worn)); const after = measure(root, clips, pairs)
if (after.share > before.share) skins.forEach((s) => tuck(s, [])) // trả da về như cũ
```

Đạt khi `worst` dưới 2% ở mọi động tác. Vượt thì mở đúng `clip` và `time` nó báo ra xem.

## 3. Váy, đầm, áo dài, áo choàng

Váy gắn thẳng vào xương đùi thì khi đá chân bị kéo thành tấm cứng hoặc bay lên. Váy phải là vải:

```js
// file: skirt.js
import * as THREE from 'three'
const COLS = 28, ROWS = 10, PIN = 1, STEP = 1 / 90, LOOPS = 5, V = () => new THREE.Vector3()

/**
 * Váy, đầm, tà áo dài là vải: một lưới nhẹ 28 x 10 quanh chân, giữ độ dài, treo ở hông, trượt trên đùi và ống chân. Lưới thật uốn theo nó.
 * mesh: SkinnedMesh của váy ở tư thế gốc; bones: { hips, legs: [[đùi, gối, cổ chân], [đùi, gối, cổ chân]] }; radius: bán kính đùi và ống chân, mét;
 * shape: vải giữ dáng may tới đâu, 0,03 là lụa rũ, 0,12 vải thường, 0,25 váy xòe cứng.
 * Gọi `update(dt)` SAU mixer.update(); gọi `reset()` khi đưa nhân vật sang tư thế khác hẳn trong một khung.
 */
export function createSkirt(mesh, { hips, legs, radius = [0.085, 0.055], top = 0, shape = 0.12 }) {
  const g = (mesh.geometry = mesh.geometry.clone()), P = g.attributes.position, N = g.attributes.normal, bones = mesh.skeleton.bones, hipAt = bones.indexOf(hips); if (hipAt < 0) throw Error('váy không gắn với xương hông')
  const inv = mesh.skeleton.boneInverses[hipAt], rest = Float32Array.from(P.array), restN = Float32Array.from(N.array), h = V().setFromMatrixPosition(inv.clone().invert()), y0 = h.y + top
  let low = Infinity; const mine = []; for (const v of new Set(g.index?.array ?? P.array.keys())) if (v < P.count && P.getY(v) < y0) { mine.push(v); low = Math.min(low, P.getY(v)) }
  if (mine.length < 40 || y0 - low < 0.12) throw Error('món này không đủ dài để là váy')
  // Lưới lúc đứng yên: bán kính trung bình theo hướng và độ cao; ô trống (váy xẻ tà) mượn ô bên cạnh.
  const tall = (y0 - low) / (ROWS - 1), sum = new Float32Array(COLS * ROWS), num = new Float32Array(COLS * ROWS), place = mine.map((v) => { const x = P.getX(v) - h.x, z = P.getZ(v) - h.z; return { v, c: ((Math.atan2(x, z) / (2 * Math.PI) + 1) % 1) * COLS, r: Math.min(ROWS - 1, (y0 - P.getY(v)) / tall), l: Math.hypot(x, z) } })
  const id = (c, r) => r * COLS + ((c % COLS) + COLS) % COLS
  for (const { c, r, l } of place) { const i = id(Math.round(c), Math.round(r)); sum[i] += l; num[i]++ }
  for (let pass = 0; pass < COLS + ROWS && num.some((n) => !n); pass++) { const was = num.slice(); for (let r = 0; r < ROWS; r++) for (let c = 0; c < COLS; c++) if (!was[id(c, r)]) for (const k of [id(c - 1, r), id(c + 1, r), ...(r ? [id(c, r - 1)] : []), ...(r < ROWS - 1 ? [id(c, r + 1)] : [])]) if (was[k]) { sum[id(c, r)] += sum[k] / was[k]; num[id(c, r)]++ } }
  const net = Array.from({ length: COLS * ROWS }, (_, i) => { const a = ((i % COLS) / COLS) * 2 * Math.PI, l = sum[i] / num[i]; return V().set(h.x + Math.sin(a) * l, y0 - Math.floor(i / COLS) * tall, h.z + Math.cos(a) * l) })
  const links = [], link = (a, b, soft) => links.push([a, b, net[a].distanceTo(net[b]), soft]) // soft: vải chống co yếu hơn chống giãn, nên nhăn được
  for (let r = 0; r < ROWS; r++) for (let c = 0; c < COLS; c++) { if (r < ROWS - 1) { link(id(c, r), id(c, r + 1), 0.15); link(id(c, r), id(c + 1, r + 1), 0); link(id(c, r), id(c - 1, r + 1), 0) } link(id(c, r), id(c + 1, r), 0.3) }
  // Khung tọa độ tại mỗi nút: vuông góc với vải, dọc vải, ngang vải.
  const frame = (pos) => pos.map((p, i) => { const c = i % COLS, r = Math.floor(i / COLS), down = V().subVectors(pos[id(c, Math.min(ROWS - 1, r + 1))], pos[id(c, Math.max(0, r - 1))]).normalize(), side = V().subVectors(pos[id(c + 1, r)], pos[id(c - 1, r)]).normalize(), out = V().crossVectors(down, side).normalize(); return [out, down, V().crossVectors(out, down)] })
  const spot = (pos, fr, { c, r }, p, f) => { p.set(0, 0, 0); f.forEach((x) => x.set(0, 0, 0)); const c0 = Math.floor(c), r0 = Math.min(ROWS - 2, Math.floor(r)), u = c - c0, w = r - r0; for (const [i, k] of [[id(c0, r0), (1 - u) * (1 - w)], [id(c0 + 1, r0), u * (1 - w)], [id(c0, r0 + 1), (1 - u) * w], [id(c0 + 1, r0 + 1), u * w]]) { p.addScaledVector(pos[i], k); f.forEach((x, a) => x.addScaledVector(fr[i][a], k)) } f.forEach((x) => x.normalize()) }
  const p = V(), f = [V(), V(), V()], q = V(), fr0 = frame(net); for (const s of place) { spot(net, fr0, s, p, f); q.fromArray(rest, s.v * 3).sub(p); s.o = f.map((x) => q.dot(x)); q.fromArray(restN, s.v * 3); s.n = f.map((x) => q.dot(x)) }
  // Các đỉnh này chỉ theo xương hông; phần còn lại do mô phỏng lo.
  g.setAttribute('skinIndex', g.attributes.skinIndex.clone()); g.setAttribute('skinWeight', g.attributes.skinWeight.clone()); for (const { v } of place) { g.attributes.skinIndex.setXYZW(v, hipAt, 0, 0, 0); g.attributes.skinWeight.setXYZW(v, 1, 0, 0, 0) }
  P.setUsage(THREE.DynamicDrawUsage); mesh.frustumCulled = false

  const root = mesh.parent, now = net.map((x) => x.clone()), old = net.map((x) => x.clone()), m = new THREE.Matrix4(), back = new THREE.Matrix4(), rootInv = new THREE.Matrix4(), axis = V(), d = V(), n = V(), mid = V(), outs = net.map(() => V()); let time = 0, fresh = true, lastParts = 1
  const joints = legs.map((l) => l.map(V)), from = legs.map((l) => l.map(V)), to = legs.map((l) => l.map(V)), shapeFrom = net.map(V), shapeTo = net.map(V)
  const clear = (p, a, b, ra, rb) => { axis.subVectors(b, a); const u = THREE.MathUtils.clamp(d.subVectors(p, a).dot(axis) / axis.lengthSq(), 0, 1), r = ra + (rb - ra) * u; d.subVectors(p, mid.copy(a).addScaledVector(axis, u)); const l = d.length(); if (l < r && l > 1e-5) p.addScaledVector(d, (r - l) / l) }
  const push = (i, a, b, ra, rb) => { // đẩy một nút ra khỏi chân; chân đã lọt ra ngoài váy thì kéo vải vượt qua nó
    axis.subVectors(b, a); const u = THREE.MathUtils.clamp(d.subVectors(now[i], a).dot(axis) / axis.lengthSq(), 0, 1), r = ra + (rb - ra) * u; d.subVectors(now[i], mid.copy(a).addScaledVector(axis, u)); const l = d.length()
    if (l < r) { now[i].addScaledVector(d, Math.min(0.03, r - l) / (l || 1)); old[i].lerp(now[i], 0.35); return } // vải ma sát với chân
    const out = d.dot(n), side = Math.sqrt(Math.max(0, l * l - out * out)); if (out < 0 && side < r && u > 0 && u < 1) now[i].addScaledVector(n, Math.min(0.03, Math.sqrt(r * r - side * side) - out))
  }
  return {
    net: now, reset() { fresh = true },
    update(dt) {
      root.updateWorldMatrix(true, true); rootInv.copy(root.matrixWorld).invert(); m.multiplyMatrices(hips.matrixWorld, inv).premultiply(rootInv); back.copy(m).invert(); legs.forEach((l, k) => l.forEach((b, i) => to[k][i].setFromMatrixPosition(b.matrixWorld).applyMatrix4(rootInv)))
      shapeTo.forEach((x, i) => x.copy(net[i]).applyMatrix4(m))
      if (fresh) { net.forEach((x, i) => old[i].copy(now[i].copy(x).applyMatrix4(m))); time = 0; to.forEach((l, k) => l.forEach((x, i) => from[k][i].copy(x))); shapeTo.forEach((x, i) => shapeFrom[i].copy(x)) }
      time = Math.min(time + dt, 0.1); let steps = Math.floor(time / STEP); time -= steps * STEP; if (fresh) steps += 45; fresh = false; if (!steps) return
      // Chân đi từ chỗ cũ tới chỗ mới qua nhiều bước nhỏ, mỗi bước không quá 2 cm: nhảy thẳng tới nơi thì chân lọt qua vải.
      let far = 0; to.forEach((l, k) => l.forEach((x, i) => { far = Math.max(far, x.distanceTo(from[k][i])) })); const parts = Math.min(12, Math.max(1, Math.ceil(far / steps / 0.02))), all = steps * parts, h2 = (STEP / parts) ** 2, keep = 0.965 ** (1 / parts), hold = 1 - (1 - shape) ** (1 / parts), ratio = lastParts / parts; lastParts = parts
      old.forEach((x, i) => x.sub(now[i]).multiplyScalar(ratio).add(now[i])) // giữ nguyên vận tốc khi đổi cỡ bước
      net.forEach((x, i) => outs[i].copy(x).sub(h).setY(0).normalize().transformDirection(m))
      for (let s = 1; s <= all; s++) {
        joints.forEach((l, k) => l.forEach((x, i) => x.lerpVectors(from[k][i], to[k][i], s / all)))
        for (let i = 0; i < now.length; i++) {
          if (i < COLS * PIN) { old[i].copy(now[i].lerpVectors(shapeFrom[i], shapeTo[i], s / all)); continue }
          d.subVectors(now[i], old[i]).multiplyScalar(keep); if (d.length() > 0.05) d.setLength(0.05); old[i].copy(now[i]); now[i].add(d); now[i].y -= 9.8 * h2
          const wide = d.subVectors(shapeTo[i], shapeTo[i - COLS]).add(now[i - COLS]).sub(now[i]).dot(outs[i]); if (wide > 0) now[i].addScaledVector(outs[i], wide * hold) // giữ độ xòe: chỉ đẩy ra ngoài, không kéo xuống hay vào trong, vì kéo thì vải lọt qua chân
        }
        for (let k = 0; k < (parts > 2 ? 3 : LOOPS); k++) {
          for (const [a, b, len, soft] of links) { const fa = a < COLS * PIN, fb = b < COLS * PIN; if (fa && fb) continue; d.subVectors(now[b], now[a]); const l = d.length(), e = ((l - len) / (l || 1)) * (l > len ? 1 : soft); now[a].addScaledVector(d, fa ? 0 : fb ? e : e / 2); now[b].addScaledVector(d, fb ? 0 : fa ? -e : -e / 2) }
          for (let i = COLS * PIN; i < now.length; i++) { n.copy(outs[i]); for (const [a, b, c] of joints) { push(i, a, b, radius[0], (radius[0] + radius[1]) / 2); push(i, b, c, (radius[0] + radius[1]) / 2, radius[1]) } }
        }
      }
      to.forEach((l, k) => l.forEach((x, i) => from[k][i].copy(x))); shapeTo.forEach((x, i) => shapeFrom[i].copy(x))
      const pos = now.map((x) => x.clone().applyMatrix4(back)), fr = frame(pos), at = to.map((l) => l.map((x) => x.clone().applyMatrix4(back)))
      for (const s of place) { spot(pos, fr, s, p, f); q.set(0, 0, 0); f.forEach((x, a) => { p.addScaledVector(x, s.o[a]); q.addScaledVector(x, s.n[a]) })
        for (const [a, b, c] of at) { clear(p, a, b, radius[0], (radius[0] + radius[1]) / 2); clear(p, b, c, (radius[0] + radius[1]) / 2, radius[1]) } // vải giữa hai nút lún xuống đùi: đẩy từng đỉnh ra
        P.setXYZ(s.v, p.x, p.y, p.z); q.normalize(); N.setXYZ(s.v, q.x, q.y, q.z) }
      P.needsUpdate = N.needsUpdate = true
    },
    /** Vải giãn nhất bao nhiêu lần so với lúc may: dùng trong test. */
    get stretch() { return Math.max(...links.filter((l) => l[0] >= COLS * PIN).map(([a, b, len]) => now[a].distanceTo(now[b]) / len)) },
  }
}
```

```js
const skirt = createSkirt(mesh, { hips: bone('Hips'), legs: [['LeftUpLeg', 'LeftLeg', 'LeftFoot'], ['RightUpLeg', 'RightLeg', 'RightFoot']].map((l) => l.map(bone)), radius: [0.085, 0.055] })
mixer.update(dt); skirt.update(dt) // đúng thứ tự này
```

- `radius` đo trên da của chính nhân vật, cộng khoảng 0,5 cm. Nhỏ hơn chân thật là thấy da lòi.
- Khung lọt chân nặng nhất là lúc chân đá nhanh: mã trên tự chia nhỏ bước theo tốc độ chân. Đừng bỏ phần đó để chạy nhanh hơn.
- Tốn khoảng 2-4 mili giây một nhân vật mỗi khung trên máy tính. Chỉ mô phỏng 1-3 người gần máy quay; người ở xa để váy theo xương.
- Đổi bài, đổi cảnh, dịch chuyển tức thời: gọi `reset()`. Đổi động tác thì trộn 0,2 giây; đưa nhân vật về dáng chữ T một khung là váy hất tung.
- **Giới hạn đã đo:** váy ngắn, qua gối, tới nửa ống chân đạt khi đá, co gối, xoay, ngồi xổm. Váy ôm dài tới mắt cá mà đá cao hoặc ngồi xổm thì gối vẫn thò ra: may xẻ tà, hoặc không cho mặc với động tác đó.
- Váy mô phỏng không nằm trong file GLB xuất ra. Báo người dùng trước.

## 4. Phối đồ ngẫu nhiên

```js
// file: outfit.js
// Phối đồ ngẫu nhiên có luật, khóa món, mã gọi lại. Thuần dữ liệu.
const ABC = '0123456789abcdefghijklmnopqrstuvwxyz', mix = (s) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 1296, 7)
/** parts: { top: [{ id, colors, styles, blocks? }], ... }: `colors` là số màu, `styles` các phong cách hợp, `blocks` các loại không mặc cùng (đầm che áo và quần). Thứ tự món chỉ được THÊM VÀO CUỐI, nếu không mã cũ sai. */
export function randomOutfit(parts, { style = null, locked = {}, rnd = Math.random } = {}) {
  const out = {}, off = new Set(), pick = (l) => l[Math.floor(rnd() * l.length)], kinds = Object.keys(parts)
  for (const k of kinds) if (locked[k]) { out[k] = locked[k]; for (const b of parts[k][locked[k].item].blocks ?? []) off.add(b) }
  for (const k of kinds) {
    if (out[k] || off.has(k)) continue
    const fits = parts[k].map((p, i) => ({ p, i })).filter(({ p }) => (!style || p.styles.includes(style)) && !(p.blocks ?? []).some((b) => out[b])); if (!fits.length) continue
    const { p, i } = pick(fits); if (p.optional && rnd() < 0.5) continue
    out[k] = { item: i, color: Math.floor(rnd() * p.colors) }; for (const b of p.blocks ?? []) off.add(b)
  }
  return out
}
/** Mã ngắn để chép cho nhau; có số kiểm nên gõ nhầm thì báo sai chứ không ra bộ khác. */
export function toCode(outfit, parts) { const s = '1' + Object.keys(parts).map((k) => { const o = outfit[k]; return o ? ABC[Math.floor((o.item + 1) / 36)] + ABC[(o.item + 1) % 36] + ABC[o.color] : '000' }).join(''), c = mix(s); return s + ABC[Math.floor(c / 36)] + ABC[c % 36] }
export function fromCode(code, parts) {
  const c = String(code).trim().toLowerCase(), kinds = Object.keys(parts), n = 1 + kinds.length * 3; if (c.length !== n + 2 || c[0] !== '1' || /[^0-9a-z]/.test(c) || mix(c.slice(0, n)) !== parseInt(c.slice(n), 36)) return null
  const out = {}; for (const [i, k] of kinds.entries()) { const item = parseInt(c.slice(1 + i * 3, 3 + i * 3), 36) - 1, color = parseInt(c[3 + i * 3], 36); if (item < 0) continue; const p = parts[k][item]; if (!p || color >= p.colors) return null; out[k] = { item, color } }
  return out
}
```

- Ngẫu nhiên hoàn toàn thì phần lớn trông rối. Gắn `styles` cho từng món (dạo phố, công sở, lễ hội…), mỗi phong cách một bảng 4-6 màu hợp nhau; có thêm nút "trộn tự do".
- Khóa từng món, quay lại bộ trước (Z), tới (X), ngẫu nhiên (phím cách).
- Món mới chỉ thêm vào **cuối** danh sách để mã cũ còn đúng.
- Đổi màu bằng `material.color` nhân lên texture sáng màu, hoặc mặt nạ vùng; đừng làm mỗi màu một file ảnh.

## 5. Tủ đồ

- Ô món hiện **ảnh thật** của món: vẽ một lần bằng `WebGLRenderTarget` lúc nạp, cất lại. Không dùng tên file hay chữ.
- Tải file khi người dùng bấm vào món; tải trước món đang mặc và các món đang thấy. Giải phóng `geometry`, `material`, `texture` của món đã cởi khi vượt khoảng 30 món.
- Đang tải thì giữ bộ cũ trên người, xong mới đổi; không để nhân vật trần giữa chừng.
- Nhân vật cử động nhẹ khi đứng, và đổi đồ ngay trong lúc đang nhảy.
- Nhân vật là trẻ em hoặc trông như trẻ em: không làm đồ bó, hở hay gợi cảm.

## 6. Nghiệm thu

1. Mọi món ghép với mọi món cùng mặc được: `check-clothes` dưới 2%, chạy trong `npm test`.
2. 500 bộ ngẫu nhiên: không bộ nào thiếu áo hoặc quần, `fromCode(toCode(x))` ra lại đúng `x`, mã gõ sai trả `null`.
3. Mặc, cởi 50 lần: `renderer.info.memory` không tăng.
4. Chụp mỗi món ở ba tư thế khó (giơ tay, co gối, vặn mình), mở ảnh ra xem.
5. Giấy phép: file nhân vật mẫu thường cho dùng trong game nhưng **không cho phát lại file gốc**. Có nút "Tải GLB" thì đọc kỹ điều này trước.
