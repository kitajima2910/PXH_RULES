---
name: stylized-vfx
description: >-
  Làm hiệu ứng (VFX) đẹp cho Three.js: nổ, va chạm, vệt chém, kiếm khí, đạn phép, sóng xung kích, tia sét, khiên, trận pháp, hạt và shader. Dùng khi cần hiệu ứng mới hoặc nâng cấp hiệu ứng trông thô, đơn điệu.
---

# VFX cách điệu cho Three.js

Project đã có module hiệu ứng dùng chung thì mở rộng nó, không viết bản thứ hai.

## 1. Đẹp là nhờ nhiều lớp mỏng, đúng nhịp

| Lớp | Việc | Cách làm |
|---|---|---|
| Lõi | Điểm sáng nhất, gần trắng | Nhỏ, cộng sáng, tắt sớm |
| Thân | Hình và màu chủ đạo | Vành, lưỡi, tia: có hướng rõ, mép sắc |
| Hạt | Sức sống | Bay nhanh rồi chậm lại, nhỏ dần |
| Khói, bụi | Sức nặng | Trộn thường, tối, nở chậm, tan sau cùng |
| Nháy | Cú va | Bật rồi tắt trong 0,1–0,2 giây |

Một hình tròn mờ một màu luôn trông rẻ. Bắt đầu từ **hình khối** (liềm, gai, vành vỡ, tia tỏa); bloom và hạt chỉ thêm vào sau.

**Ba pha:** báo trước 0,08–0,3 giây (tụ, co lại) → trúng 0,06–0,14 giây (nhanh nhất, sáng nhất) → tan 0,25–0,7 giây. Vào nhanh, tan chậm; không dùng chuyển động đều. Bỏ pha báo trước thì cú đánh nhẹ tênh. Đòn thường dài 0,25–0,4 giây, nổ 0,6–1,2 giây.

**Màu:** ba tông cho mỗi hệ: lõi gần trắng, thân bão hòa, viền tối. Mọi bộ phận (hạt, mảnh vỡ, tia) lấy từ ba tông đó. Không đẩy mọi thứ về trắng: người chơi đọc chiêu bằng màu.

## 2. Mẫu: cú va chạm nhiều lớp

Trạng thái chỉ phụ thuộc `t` (0..1) và hạt giống, nên tạm dừng, tua và chụp ảnh ở đúng một thời điểm đều được. Hai draw call; dùng lại qua pool.

```js
// file: impact.js
import * as THREE from 'three'

const rng = (s) => () => { s = (s + 0x6d2b79f5) | 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296 }
const outCubic = (x) => 1 - (1 - x) ** 3
const glow = { transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, side: THREE.DoubleSide, forceSinglePass: true } // thiếu forceSinglePass thì mỗi vật hai mặt tốn hai lượt vẽ

/** Vành vỡ + lõi sáng (một mặt phẳng) và các tia tỏa (InstancedMesh). Gọi evaluate(t) mỗi khung với t = tuổi / duration. */
export function createImpact({ hot = 0xfff4d6, main = 0xff8a2a, dark = 0x8a1c10, size = 1, sparks = 18, seed = 1, duration = 0.7 } = {}) {
  const group = new THREE.Group(), rand = rng(seed), dummy = new THREE.Object3D()
  const uniforms = { uT: { value: 0 }, uSeed: { value: rand() * 100 }, uHot: { value: new THREE.Color(hot) }, uMain: { value: new THREE.Color(main) }, uDark: { value: new THREE.Color(dark) } }
  const burst = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), new THREE.ShaderMaterial({
    ...glow, uniforms,
    vertexShader: 'varying vec2 vP; void main() { vP = position.xy; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
    fragmentShader: /* glsl */`
      varying vec2 vP; uniform float uT, uSeed; uniform vec3 uHot, uMain, uDark;
      void main() {
        float r = length(vP), a = atan(vP.y, vP.x);
        float torn = 0.5 + 0.25 * sin(a * 5.0 + uSeed) + 0.25 * sin(a * 11.0 - uSeed * 1.7); // mép rách, không tròn trơn
        float R = mix(0.15, 0.9, 1.0 - pow(1.0 - uT, 3.0)), keep = smoothstep(0.0, 0.35, torn + 0.2 - uT * 0.95); // vành đứt dần, đầu mỗi mảnh thon lại
        float w = mix(0.3, 0.08, uT) * (0.5 + torn) * keep + 0.001;
        float ring = smoothstep(R - w, R, r) * (1.0 - smoothstep(R, R + 0.03 * keep + 0.001, r)) * step(0.02, keep);
        float cool = smoothstep(0.1, 0.5, uT), size = 0.42 * (1.0 - smoothstep(0.05, 0.4, uT)); // lõi co lại và ngả màu, không mờ đi thành cục xám
        float core = (1.0 - smoothstep(size * 0.5, size + 0.001, r)) * step(0.01, size);
        vec3 c = mix(uDark, uMain, smoothstep(R - w, R, r)); c = mix(c, uHot, smoothstep(R - w * 0.35, R, r) * (1.0 - cool));
        gl_FragColor = vec4(c * ring * (1.0 - uT * uT) * 1.5 + mix(uHot * 1.6, uMain, cool) * core, 1.0);
        #include <colorspace_fragment>
      }`,
  }))
  const shard = new THREE.InstancedMesh(new THREE.ConeGeometry(0.03, 1, 4).translate(0, 0.5, 0), new THREE.MeshBasicMaterial({ ...glow, color: 0xffffff }), sparks)
  const rays = Array.from({ length: sparks }, (_, i) => ({ angle: ((i + rand() * 0.8) / sparks) * Math.PI * 2, far: 0.7 + rand() * 0.8, len: 0.25 + rand() * 0.4, late: rand() * 0.12 }))
  const cHot = new THREE.Color(hot), cMain = new THREE.Color(main), c = new THREE.Color()
  shard.instanceMatrix.setUsage(THREE.DynamicDrawUsage)
  shard.frustumCulled = false
  group.add(burst, shard); group.scale.setScalar(size); group.visible = false
  return {
    group, duration,
    evaluate(t) {
      group.visible = t >= 0 && t < 1
      if (!group.visible) return
      uniforms.uT.value = t
      rays.forEach((r, i) => {
        const k = Math.min(1, Math.max(0, (t - r.late) / (1 - r.late))), out = outCubic(k) * r.far
        dummy.position.set(Math.cos(r.angle) * out, Math.sin(r.angle) * out, 0.01)
        dummy.rotation.z = r.angle - Math.PI / 2
        dummy.scale.set(1 - k, Math.max(1e-4, r.len * (1 - k)), 1 - k)
        dummy.updateMatrix(); shard.setMatrixAt(i, dummy.matrix)
        shard.setColorAt(i, c.copy(cHot).lerp(cMain, Math.min(1, k * 2)).multiplyScalar(1 - k))
      })
      shard.instanceMatrix.needsUpdate = true; shard.instanceColor.needsUpdate = true
    },
    dispose() { group.removeFromParent(); burst.geometry.dispose(); burst.material.dispose(); shard.geometry.dispose(); shard.material.dispose(); shard.dispose() },
  }
}
```

Quay `group` về camera (`group.quaternion.copy(camera.quaternion)`) hoặc theo mặt bị đánh. Cộng sáng chỉ nổi trên nền tối; cảnh ban ngày cần thêm lớp viền tối trộn thường phía sau.

## 3. Ghép vào game

- Tạo sẵn một pool cho mỗi loại; hết chỗ thì dùng lại cái cũ nhất. Không tạo geometry, material hay texture trong lúc chơi.
- Thời điểm trúng lấy từ luật chơi, không lấy từ hiệu ứng.
- Đuôi hạt của đạn nằm trong nhóm đứng yên (tọa độ thế giới); chỉ đầu đạn di chuyển.
- Đòn mạnh mới rung camera, 0,2–0,35 giây, giảm dần; có cài đặt tắt rung và tắt nháy.
- Hủy hiệu ứng là phải `dispose()` geometry, material, texture và dừng timeline.

Ngân sách mỗi hiệu ứng: đòn thường tối đa 15 draw call, đại chiêu tối đa 45. Trên điện thoại bỏ khói, giảm nửa số hạt, bỏ bloom.

## 4. Lỗi hay gặp

- `smoothstep(a, b, x)` với `a >= b` không xác định trong GLSL: máy này đẹp, máy kia mất hình. Muốn đảo chiều thì viết `1.0 - smoothstep(nhỏ, lớn, x)`.
- Hiệu ứng bị mặt đất cắt ngang: nâng tâm lên hoặc giữ mọi đỉnh trên mặt đất; đừng tắt `depthTest` cho cả hiệu ứng, nó sẽ hiện xuyên tường.
- Khói vẽ bằng ảnh vuông phải có mặt nạ tròn, nếu không lộ góc.
- Tia lửa là sprite nên luôn cùng một hướng: dùng hình kéo dài theo vận tốc.
- Vài lớp khói to phủ kín màn hình tốn hơn hàng nghìn hạt nhỏ: giới hạn cỡ trước, số lượng sau.
- Màu vượt 1.0 mà không có tone mapping hoặc bloom thì chỉ thành trắng bệt.
- Hai bản `three` trong node_modules làm thư viện hạt hỏng mà không báo lỗi: đặt `resolve.dedupe: ['three']` trong Vite và kiểm phiên bản `three` mà thư viện yêu cầu.

## 5. Quy trình

1. Chốt hệ (lửa, băng, sét), sức nặng và thời lượng.
2. Dựng trang thử chỉ có hiệu ứng, trên nền giống trong game.
3. Chụp ở khoảng 10%, 25%, 50% và 80% thời lượng rồi **nhìn từng ảnh**: hình có đọc được khi thu nhỏ không, có giống chấm tròn mờ không.
4. Sửa hình và nhịp trước, rồi mới thêm hạt, bloom, rung.
5. Vào game thật: đo FPS với số hiệu ứng nhiều nhất có thể xảy ra, kiểm console không lỗi shader. Chưa nhìn ảnh thật thì không báo là đẹp.
