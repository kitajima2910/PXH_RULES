---
name: character-animation
description: >-
  Nhân vật có xương cử động đúng: chuyển hoạt ảnh sang xương khác, đo lún đất, lơ lửng, trượt chân, gối và khuỷu gập ngược, cổ tay gãy, mũi chân bẻ, khớp lật, vòng lặp giật bằng script; dùng bản thu người thật (BVH); khớp tốc độ chân, trộn động tác thân trên, đưa tay chạm đúng vật. Dùng khi gắn, sửa hoặc nghiệm thu hoạt ảnh nhân vật 3D trong game Three.js.
---

# Hoạt ảnh nhân vật: đo trước, xem sau

Tìm model và hoạt ảnh: `free-3d-assets`. Thay quần áo, váy và da xuyên nhau: `character-outfits`. Nhảy đúng nhạc: `rhythm-game`. Giảm lưới: mục 4 của skill đó. Skill này bắt đầu từ lúc đã có file GLB có xương.

Lỗi hoạt ảnh hầu như chỉ người xem mới thấy, và thấy rất muộn. Phần lớn đo được bằng số, nên **đo mọi động tác của mọi nhân vật trước khi đưa cho người dùng xem**.

## 1. Máy đo

Cần `three` trong project. Chạy: `node tools/check-character.mjs public/models/hero.glb`. Tên động tác không phải tiếng Anh thì khai: `--loops chay,dung --air nhay,lon`.

```js
// file: tools/check-character.mjs
// node tools/check-character.mjs public/models/hero.glb [--loops walk,run,idle] [--air jump,roll]
// Mở GLB trong Node (cần three), đặt từng tư thế như game sẽ đặt, rồi đo da và khớp. LỖI thì mã thoát 1.
import fs from 'node:fs'
import * as THREE from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { MeshoptDecoder } from 'three/addons/libs/meshopt_decoder.module.js'

const [file, ...rest] = process.argv.slice(2), opt = (k) => { const i = rest.indexOf('--' + k); return i < 0 ? null : rest[i + 1].split(',') }
const LOOPS = opt('loops'), AIR = opt('air'), FRAMES = 24, DEG = 180 / Math.PI
const isLoop = (n) => (LOOPS ? LOOPS.includes(n) : /(^|[^a-z])(idle|walk|run|jog|sprint|loop|dance)/i.test(n)), isAir = (n) => (AIR ? AIR.includes(n) : /jump|fall|fly|roll|flip|climb|swim|vault|leap/i.test(n))
// Tên xương của Mixamo, Grab3D, Unreal/Quaternius, Blender Rigify, Rocketbox. Xương lạ thì thêm vào đây.
const PARTS = { hips: /^(hips?|pelvis)$/, thigh: /^(upleg|upperleg|thigh)$/, shin: /^(leg|lowerleg|calf|shin)$/, foot: /^foot$/, toe: /^(toebase|toe|toe0|ball)$/, arm: /^(arm|upperarm)$/, fore: /^(forearm|lowerarm)$/, hand: /^hand$/ }

/** Bỏ ảnh (Node không giải mã được), giữ lưới, xương và hoạt ảnh. */
async function open(path) {
  const b = fs.readFileSync(path), n = b.readUInt32LE(12), json = JSON.parse(b.toString('utf8', 20, 20 + n)), bin = b.subarray(28 + n)
  for (const k of ['images', 'textures', 'samplers']) delete json[k]
  for (const k of ['extensionsUsed', 'extensionsRequired']) json[k] = json[k]?.filter((e) => !/texture|KHR_materials/i.test(e))
  json.materials = json.materials?.map((m) => ({ name: m.name }))
  let text = Buffer.from(JSON.stringify(json)); text = Buffer.concat([text, Buffer.alloc((4 - (text.length % 4)) % 4, 32)])
  const head = Buffer.alloc(20), mid = Buffer.alloc(8)
  head.write('glTF'); head.writeUInt32LE(2, 4); head.writeUInt32LE(28 + text.length + bin.length, 8); head.writeUInt32LE(text.length, 12); head.write('JSON', 16); mid.writeUInt32LE(bin.length, 0); mid.write('BIN\0', 4)
  const all = Buffer.concat([head, text, mid, bin])
  return new GLTFLoader().setMeshoptDecoder(MeshoptDecoder).parseAsync(all.buffer.slice(all.byteOffset, all.byteOffset + all.length), '')
}
const { scene, animations } = await open(file), skins = [], bones = {}, errors = [], notes = []
scene.traverse((o) => { if (o.isSkinnedMesh) skins.push(o) })
if (!skins.length) { console.error('LỖI: file không có lưới gắn xương'); process.exit(1) }
for (const b of new Set(skins.flatMap((s) => s.skeleton.bones))) {
  let n = b.name.replace(/^mixamorig\d*|^DEF-|^ORG-|^Bip0?1_?/i, ''), side = ''
  const m = /^(left|right)[_ ]?(.+)$/i.exec(n) ?? (/^(.+?)[_.-]?([lr])$/i.exec(n)?.slice(1).reverse() ?? null) ?? /^([lr])_(.+)$/i.exec(n)
  const [s, base] = m ? (m.length === 2 ? m : [m[1], m[2]]) : ['', n]; if (s) { side = s[0].toUpperCase(); n = base }
  for (const [k, re] of Object.entries(PARTS)) if (re.test(n.toLowerCase().replace(/[^a-z0-9]/g, ''))) bones[(k === 'hips' ? '' : side) + k] ??= b
}
const missing = ['hips', ...['L', 'R'].flatMap((s) => ['thigh', 'shin', 'foot', 'arm', 'fore', 'hand'].map((k) => s + k))].filter((k) => !bones[k])
if (missing.length) { console.error(`DỪNG: không nhận ra xương ${missing.join(', ')}. Xương trong file: ${[...new Set(skins.flatMap((s) => s.skeleton.bones.map((b) => b.name)))].join(' ')}`); process.exit(1) }

const at = (k) => bones[k].getWorldPosition(new THREE.Vector3()), mixer = new THREE.AnimationMixer(scene), v = new THREE.Vector3()
let action = null
function pose(clip, t) { if (action?.getClip() !== clip) { action?.stop(); action = mixer.clipAction(clip).play() } action.time = t; mixer.update(0); scene.updateMatrixWorld(true); for (const s of skins) s.skeleton.update() }
/** Điểm thấp nhất, cao nhất của da; bỏ bớt đỉnh khi lưới nặng. */
function reach() {
  let low = Infinity, high = -Infinity
  for (const s of skins) { const n = s.geometry.attributes.position.count, step = Math.max(1, Math.floor(n / 12000)); for (let i = 0; i < n; i += step) { s.localToWorld(s.getVertexPosition(i, v)); low = Math.min(low, v.y); high = Math.max(high, v.y) } }
  return { low, high }
}
/** Đỉnh thuộc hẳn về bàn tay: đo được cổ tay cả khi bộ xương không có ngón. */
const hands = Object.fromEntries(['L', 'R'].map((side) => {
  const own = new Set(); bones[side + 'hand'].traverse((b) => own.add(b)); const list = []
  for (const s of skins) { const { skinIndex: a, skinWeight: w } = s.geometry.attributes; for (let i = 0; i < a.count; i++) { let sum = 0; for (let k = 0; k < 4; k++) if (own.has(s.skeleton.bones[a.getComponent(i, k)])) sum += w.getComponent(i, k); if (sum > 0.9) list.push([s, i]) } }
  return [side, list.filter((_, i) => i % Math.ceil(list.length / 400) === 0)]
}))
function wrist(side) {
  if (hands[side].length < 12) return 0
  const mid = new THREE.Vector3(); for (const [s, i] of hands[side]) mid.add(s.localToWorld(s.getVertexPosition(i, v)))
  const hand = at(side + 'hand'); return mid.divideScalar(hands[side].length).sub(hand).angleTo(hand.clone().sub(at(side + 'fore'))) * DEG
}

scene.updateMatrixWorld(true)
const stand = animations.filter((a) => /idle|stand|dung/i.test(a.name) && !/crouch|sit|swim|climb|hang|ledge|kneel/i.test(a.name)).sort((a, b) => a.name.length - b.name.length)[0]; if (stand) pose(stand, 0)
const body = reach(), tall = body.high - body.low, size = tall / 1.7, left = at('Lthigh').sub(at('Rthigh')).setY(0).normalize(), front = new THREE.Vector3(-left.z, 0, left.x)
/** Góc giữa ống chân và bàn chân, độ; bộ xương không có mũi chân thì bỏ qua. */
const ankle = (s) => bones[s + 'toe'] ? at(s + 'foot').sub(at(s + 'shin')).angleTo(at(s + 'toe').sub(at(s + 'foot'))) * DEG : null
const flat = { L: ankle('L'), R: ankle('R') }
const tris = skins.reduce((n, s) => n + (s.geometry.index?.count ?? s.geometry.attributes.position.count) / 3, 0)
console.log(`${file}: ${(fs.statSync(file).size / 1048576).toFixed(2)} MB, ${Math.round(tris).toLocaleString('vi')} tam giác, cao ${tall.toFixed(2)} m, nhìn về ${Math.abs(front.z) > Math.abs(front.x) ? (front.z > 0 ? '+z' : '-z') : front.x > 0 ? '+x' : '-x'}`)
if (tall < 0.3 || tall > 4) notes.push(`cao ${tall.toFixed(2)} m: sai đơn vị? Các mức đo bên dưới tính theo chiều cao này`)
if (!animations.length) errors.push('file không có hoạt ảnh')

for (const clip of animations) {
  const bad = [], hint = [], L = clip.duration, name = clip.name, legs = ['L', 'R'].flatMap((s) => ['thigh', 'shin', 'foot'].map((k) => bones[s + k])), KEYS = ['Lfoot', 'Rfoot', 'Lhand', 'Rhand', 'hips'], rows = []
  let low = Infinity, sunk = -1, knee = 1, elbow = 180, bend = 0, move = 0, toes = 0, flip = [0, 0, '']
  for (let i = 0; i <= FRAMES; i++) {
    pose(clip, (L * i) / FRAMES * 0.9999)
    const r = reach(); if (r.low < low) { low = r.low; sunk = i }
    const joints = KEYS.map(at); rows.push(joints); if (i) move = Math.max(move, ...joints.map((p, k) => p.distanceTo(rows[0][k])))
    const side = at('Lthigh').sub(at('Rthigh')).normalize()
    for (const s of ['L', 'R']) {
      const a = at(s + 'shin').sub(at(s + 'thigh')).normalize(), b = at(s + 'foot').sub(at(s + 'shin')).normalize(); knee = Math.min(knee, a.cross(b).dot(side))
      elbow = Math.min(elbow, at(s + 'arm').sub(at(s + 'fore')).angleTo(at(s + 'hand').sub(at(s + 'fore'))) * DEG); bend = Math.max(bend, wrist(s)); if (flat[s] !== null) toes = Math.max(toes, ankle(s) - flat[s])
    }
  }
  // Bản thu chuyển động hay có khớp lật 150-180° trong một khung: mắt thấy chân giật, đo thưa thì sót.
  let last = null; for (let t = 0; t < L; t += 1 / 30) { pose(clip, t); const q = legs.map((b) => b.quaternion.clone()); last?.forEach((x, k) => { const a = x.angleTo(q[k]) * DEG; if (a > flip[0]) flip = [a, t, legs[k].name] }); last = q }
  const still = move < 0.004 * size, travel = rows.at(-1)[4].clone().sub(rows[0][4]).setY(0).length(), loop = isLoop(name) && !still
  if (still) hint.push('đứng im (tư thế, hoặc xương không khớp tên)')
  if (low < -0.03 * size) bad.push(`lún đất ${(-low * 100).toFixed(1)} cm ở ${Math.round((sunk / FRAMES) * 100)}%`)
  if (!isAir(name) && low > 0.04 * size) bad.push(`lơ lửng ${(low * 100).toFixed(1)} cm suốt động tác`)
  if (knee < -0.25) bad.push(`gối gập ngược (${knee.toFixed(2)})`)
  if (toes > 45) (toes > 75 ? bad : hint).push(`mũi chân bẻ lên ${toes.toFixed(0)}°`)
  if (flip[0] > 75) (flip[0] > 110 ? bad : hint).push(`khớp ${flip[2]} lật ${flip[0].toFixed(0)}° trong một khung ở giây ${flip[1].toFixed(2)}`)
  if (elbow < 15) bad.push(`khuỷu gập xuyên tay (${elbow.toFixed(0)}°)`)
  if (bend > 85) (bend > 100 ? bad : hint).push(`cổ tay bẻ ${bend.toFixed(0)}°`)
  if (loop && travel < 0.3 * size) { const gap = Math.max(...rows[0].map((p, k) => p.distanceTo(rows.at(-1)[k]))); if (gap > 0.05 * size) bad.push(`vòng lặp giật ${(gap * 100).toFixed(0)} cm`) }
  if (travel > 0.3 * size) hint.push(`tự đi ${travel.toFixed(2)} m (root motion): bỏ phần tịnh tiến của hông nếu luật chơi tự di chuyển nhân vật`)
  else if (loop && !/idle|dance/i.test(name) && move > 0.2 * size) { // chân trụ lùi nhanh bao nhiêu thì nhân vật phải đi bấy nhiêu
    const N = 200, speeds = []
    for (const s of ['L', 'R']) {
      const k = bones[s + 'toe'] ? s + 'toe' : s + 'foot', p = Array.from({ length: N + 1 }, (_, i) => { pose(clip, (L * i) / N * 0.9999); return at(k) }), floor = Math.min(...p.map((q) => q.y))
      for (let i = 1; i <= N; i++) if (p[i].y < floor + 0.025 * size && p[i - 1].y < floor + 0.025 * size) speeds.push(p[i].clone().sub(p[i - 1]).setY(0).length() / (L / N))
    }
    speeds.sort((a, b) => a - b); const q = (k) => speeds[Math.floor(k * (speeds.length - 1))]
    if (speeds.length > 8) { hint.push(`chân khớp đất ở ${q(0.5).toFixed(2)} m/s`); if ((q(0.8) - q(0.2)) / q(0.5) > 0.35) hint.push('bước không đều, vẫn trượt nhẹ') }
  }
  console.log(`  ${bad.length ? 'LỖI' : 'ĐẠT'} ${name} (${L.toFixed(2)} giây)${[...bad, ...hint].map((x) => ' | ' + x).join('')}`)
  if (bad.length) errors.push(name)
}
for (const n of notes) console.log('  CHÚ Ý ' + n)
console.log(errors.length ? `LỖI ở ${errors.length} chỗ: ${errors.join(', ')}` : 'ĐẠT phần đo được. Vẫn phải xem từng động tác quay chậm bằng mắt.')
process.exit(errors.length ? 1 : 0)
```

| Báo | Nguyên nhân thường gặp |
|---|---|
| `lún đất` | Chân nhân vật dài khác bộ xương gốc; ba lô, mũ chạm đất khi lộn. Nâng **thân**, rồi gập tay chân cho chạm đất; nâng cả người thì tay chân lơ lửng |
| `lơ lửng` | Hông không được nhân theo tỉ lệ chiều dài chân |
| `gối gập ngược`, `khuỷu gập xuyên tay` | Hai bộ xương có tư thế gốc khác nhau (tay buông và tay dang) mà chép thẳng góc quay |
| `cổ tay bẻ` | Bàn tay hai bộ hướng khác nhau. Xoay theo hướng ngón và lòng bàn tay |
| `mũi chân bẻ lên` | Bàn chân hai bộ xương có hướng gốc khác nhau. Dáng ngồi thấp, đẩy vật có thể tới 60°; đứng, đi, nhảy múa thì đưa về lên 30°, xuống 50°, ngang 20°; phần thừa dồn về gối và háng, giữ mũi chân đứng yên trên sàn |
| `khớp … lật` | Lỗi máy thu trong bản thu chuyển động. Bỏ đoạn đó, lấy đoạn khác; làm mượt không cứu được |
| `vòng lặp giật` | Khung cuối khác khung đầu, hoặc cắt sai đoạn |
| `đứng im` | Tên xương trong hoạt ảnh không khớp tên xương trong model |

`cổ tay bẻ` chỉ tính theo góc, **không biết bàn tay bị lật** mặt trước ra sau. Phải nhìn: đứng yên thì lòng bàn tay hướng vào đùi, ngón cái phía trước.

## 2. Chuyển hoạt ảnh sang bộ xương khác

Làm trong Blender headless, theo thứ tự:

1. Lập bảng tên xương hai bên. Cùng tên chưa chắc cùng chỗ: có bộ gọi đốt sống dưới cùng là `Spine02`.
2. Với từng xương, lấy góc quay **so với tư thế gốc trong hệ thế giới**, nhân với phần lệch giữa hai tư thế gốc. Không chép góc quay cục bộ.
3. Dịch chuyển hông nhân tỉ lệ chiều dài chân (đùi cộng cẳng), không phải chiều cao: mũ và tóc làm sai chiều cao.
4. Bàn chân: chỉ bỏ phần xoay ngang giữa hai tư thế gốc, giữ đế phẳng.
5. Bàn tay không có xương ngón: đọc hướng từ lưới. Hướng mỏng nhất là lòng và mu; **ngón cái** cho biết mặt nào là lòng. Không giả định mọi nhân vật đứng gốc úp tay.
6. Quaternion hai khung liền nhau có tích vô hướng âm thì đảo dấu, nếu không tay quay một vòng.
7. Xuất rồi chạy máy đo ở mục 1 **trên file GLB**, không đo trong Blender.

Lưu file `.blend` sau bước giảm lưới và nướng texture (vài phút), để lần sau chỉ làm lại động tác (vài giây).

Giảm lưới xong thấy vết rách nhỏ dù lưới kín: tam giác mới đọc nhầm khoảng trống đen giữa các mảnh texture. Trải lại UV rồi nướng màu, độ nhám, normal từ bản gốc.

### Bản thu người thật (BVH)

Kho CMU (`mocap.cs.cmu.edu`) miễn phí, dùng thương mại được, không bán lại nguyên kho; ghi nguồn vào `ASSETS_LICENSE.md`. Three.js đọc bằng `BVHLoader`. Kinh nghiệm:

- Khung 0 thường là dáng chữ T, dùng làm tư thế gốc cho bước 2. Đơn vị không phải mét: nhân theo chiều dài chân.
- Bản thu không có ngón tay: tự đặt ngón cong nhẹ và khép, đừng để bàn tay xòe cứng.
- Làm mượt bằng trung bình có trọng số khoảng 7 khung ở 120 khung/giây để bỏ rung của điểm đánh dấu.
- Bỏ đoạn chống tay xuống sàn, đoạn nhảy đôi và đoạn gập người sâu: sang nhân vật khác vóc thì tay lơ lửng.
- Nối hai đoạn ở chỗ hai tư thế giống nhau nhất, trộn 0,2-0,4 giây, giữ bàn chân trụ đứng yên khi trộn.
- **Vũ đạo của ca sĩ, nhóm nhạc có chủ:** không chép, chỉ làm động tác riêng cùng phong cách.

## 3. Phát trong game

- **Chân không trượt:** `action.timeScale = tốc độ thật / tốc độ chân`, lấy số "chân khớp đất ở … m/s" của máy đo. Đi và chạy là hai clip; đổi clip ở khoảng giữa hai tốc độ. Nhân vật nhỏ hơn thì số này nhỏ theo, đo từng người.
- Luật quyết định vị trí, hoạt ảnh chạy theo. Clip tự di chuyển (`tự đi … m`): bỏ phần ngang của hông, và để luật đi đúng quãng đường đó trong đúng thời gian đó.
- Trộn 0,1–0,2 giây; bị đánh, chạm đất thì 0,05 giây để có lực.
- **Vừa chạy vừa ném:** clip ném chỉ giữ track của thân trên, để chân vẫn chạy:

```js
const LOWER = /(Hips|UpLeg|Leg|Foot|Toe|pelvis|thigh|calf|shin|ball)/i
const upper = clip.clone(); upper.tracks = clip.tracks.filter((t) => !LOWER.test(t.name))
```

- Bốn nhân vật khác hình thì **không khác chỉ số**, trừ khi luật cố ý. Luật không cần biết ai là ai.
- Tay chạm đúng vật (bám mép, chống rào): sau `mixer.update()`, gập khuỷu bằng IK hai khớp cho cổ tay tới điểm chạm, tăng dần trong 0,1 giây. Lệch dưới 5 cm thì mắt không thấy.
- Vật cầm trên tay: gắn vào xương bàn tay; đổi động tác thì đổi góc cầm.

## 4. Người dùng xem

Làm một trang riêng (`character.html`) chọn nhân vật, động tác, chậm 2–10 lần, dừng ở một khung, tô đen cả người. Địa chỉ mở thẳng tới một tư thế, ví dụ `?who=ha&clip=climb&t=0.4&view=side`, để người dùng báo lỗi bằng một link.

Tô đen mà vẫn phân biệt được từng nhân vật khi đang chạy thì dáng mới đủ khác nhau. Hai đội phân biệt bằng màu **và** hoa văn, cho người mù màu.

## 5. Nghiệm thu

1. Máy đo báo `ĐẠT` cho mọi nhân vật, chạy trong `npm test`. Lỗi bỏ qua có chủ ý (mũ lún khi lộn) thì ghi lý do.
2. Chụp mỗi động tác ở 3 khung, 2 góc nhìn, ghép thành một tấm và **mở ra xem**.
3. Người dùng xem trang nhân vật quay chậm rồi mới gọi là xong.
