---
name: scene-clarity
description: >-
  Làm cảnh Three.js dễ đọc: nhìn thấy nhân vật và đồ vật bị cây, nhà che khuất; ô sáng, vùng tấn công, tầm nhìn hiện đúng theo luật chơi mà không cần thêm đèn; ảnh thu nhỏ chụp từ chính model cho bản đồ, túi đồ. Dùng cho game nhìn từ trên, chiến thuật, giải đố, nhập vai.
---

# Cảnh 3D dễ đọc

Cảnh đẹp mà người chơi không biết mình đang ở đâu thì vẫn là hỏng. Ba mẫu dưới đây rẻ, ghép được vào game có sẵn, không đổi model.

## 1. Thấy được vật bị che

Phần bị che hiện mờ xuyên qua vật chắn; phần đang nhìn thấy giữ nguyên. Chỉ vật được đánh dấu mới tốn thêm hai lượt vẽ, vật chắn không phải sửa gì.

```js
// file: ghost.js
import * as THREE from 'three'

// Lượt 1 ghi vào stencil những điểm vật đang thật sự hiện ra. Lượt 2 chỉ tô nơi bị che và chưa được ghi,
// nên tay không hiện xuyên qua thân của chính nó.
const STENCIL = { stencilWrite: true, stencilRef: 1, stencilZPass: THREE.ReplaceStencilOp }
const mark = new THREE.MeshBasicMaterial({ colorWrite: false, depthWrite: false, transparent: true, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2, ...STENCIL })

/** Renderer phải tạo với `stencil: true`. Trả { show(on), dispose() }. */
export function addGhost(object, { color = null, opacity = 0.6 } = {}) {
  const made = [], looks = new Map(), solid = []
  const look = (m) => {
    if (!looks.has(m)) looks.set(m, new THREE.MeshBasicMaterial({ map: color ? null : m.map ?? null, color: color ?? m.color ?? '#ffffff', vertexColors: !color && m.vertexColors, transparent: true, opacity, depthWrite: false, depthFunc: THREE.GreaterDepth, ...STENCIL, stencilFunc: THREE.NotEqualStencilFunc }))
    return looks.get(m)
  }
  object.traverse((o) => { if (o.isMesh && !o.isInstancedMesh && !Array.isArray(o.material) && !o.material.transparent) solid.push(o) })
  for (const o of solid) for (const [material, order] of [[mark, 2], [look(o.material), 3]]) {
    const g = o.isSkinnedMesh ? new THREE.SkinnedMesh(o.geometry, material) : new THREE.Mesh(o.geometry, material)
    if (o.isSkinnedMesh) g.bind(o.skeleton, o.bindMatrix) // chung xương nên luôn cùng tư thế
    if (o.morphTargetInfluences) g.morphTargetInfluences = o.morphTargetInfluences
    g.renderOrder = order; g.visible = false; g.frustumCulled = false; g.raycast = () => {}
    o.add(g); made.push(g)
  }
  return {
    show(on) { for (const g of made) g.visible = on },
    dispose() { for (const g of made) g.removeFromParent(); for (const m of looks.values()) m.dispose() },
  }
}
```

- `new THREE.WebGLRenderer({ stencil: true })`: Three.js từ bản 163 mặc định **tắt** stencil; quên thì vật hiện bóng mờ đè lên chính nó. Có hậu kỳ thì render target cũng cần `stencilBuffer: true`.
- Gọi `show(true)` chỉ khi vật đang bị che (biết từ luật chơi hoặc một tia từ camera), không bật thường trực cho mọi vật.
- Nhân vật nhiều mảnh nhiều màu: truyền một `color` chung cho phần bóng, nếu không mảnh phía sau có thể lẫn vào mảnh phía trước.
- Bỏ qua `InstancedMesh` và vật nhiều vật liệu: tách nhân vật, đồ quan trọng thành mesh riêng.

## 2. Ô sáng theo luật chơi, không thêm đèn

Luật chơi quyết định ô nào sáng, ô nào nguy hiểm, ô nào đi được. Ghi vào một ảnh nhỏ mỗi ô một điểm; mọi vật liệu đọc ảnh đó. Mặt đất, cỏ, đồ vật và nhân vật cùng sáng khi đứng trong ô, và hình **không bao giờ lệch** với luật. Một đèn chính là đủ.

```js
// file: tile-light.js
import * as THREE from 'three'

/** Sân w x h ô, mỗi ô 1 đơn vị, tâm sân ở gốc tọa độ, trục x và z. */
export function createTileLight(w, h, { power = 1, height = 1.2 } = {}) {
  const data = new Uint8Array(w * h * 4), map = new THREE.DataTexture(data, w, h)
  map.needsUpdate = true
  const uniforms = { tileMap: { value: map }, tileSize: { value: new THREE.Vector2(w, h) }, tilePower: { value: power } }
  return {
    power: uniforms.tilePower,
    /** Màu của ô (cột, hàng); null là tắt. Đổi xong mọi ô thì gọi commit(). */
    set(column, row, color) { const c = color ? new THREE.Color(color).convertLinearToSRGB() : { r: 0, g: 0, b: 0 }; data.set([c.r * 255, c.g * 255, c.b * 255, 255].map(Math.round), (row * w + column) * 4) },
    commit() { map.needsUpdate = true },
    /** Gọi một lần cho mỗi vật liệu có tham gia. Cần vật liệu có chịu sáng (Standard, Lambert, Phong). */
    apply(material) {
      const old = material.onBeforeCompile, key = material.customProgramCacheKey()
      material.onBeforeCompile = (s, renderer) => {
        old.call(material, s, renderer)
        Object.assign(s.uniforms, uniforms)
        s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vTileAt;').replace('#include <project_vertex>', `#include <project_vertex>
          vec4 tileAt = vec4(transformed, 1.);
          #ifdef USE_INSTANCING
            tileAt = instanceMatrix * tileAt;
          #endif
          vTileAt = (modelMatrix * tileAt).xyz;`)
        s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nvarying vec3 vTileAt; uniform sampler2D tileMap; uniform vec2 tileSize; uniform float tilePower;').replace('#include <emissivemap_fragment>', `#include <emissivemap_fragment>
          vec2 tile = vTileAt.xz + tileSize * .5;
          if (all(greaterThanEqual(tile, vec2(0.))) && all(lessThan(tile, tileSize))) {
            vec2 off = abs(fract(tile) - .5);
            float edge = 1. - smoothstep(.44, .5, max(off.x, off.y)); // viền ô tối hơn một chút để đếm được ô
            vec3 lamp = texelFetch(tileMap, ivec2(tile), 0).rgb;
            totalEmissiveRadiance += (diffuseColor.rgb + .04) * lamp * lamp * tilePower * (.4 + .6 * edge) * (1. - .6 * smoothstep(0., ${height.toFixed(2)}, vTileAt.y));
          }`)
      }
      material.customProgramCacheKey = () => key + '|tile' + height
      material.needsUpdate = true
      return material
    },
    dispose() { map.dispose() },
  }
}
```

- Màu có nghĩa thì kèm ký hiệu cho người mù màu. Chụp ảnh, đổi sang đen trắng: ô sáng và ô tối phải còn phân biệt được; không thì tăng `power` hoặc hạ nền.
- Cần WebGL 2. `ShaderMaterial` và `MeshBasicMaterial` không nhận được, phải tự chèn.
- Ô không vuông 1 đơn vị thì thu phóng nhóm chứa sân, hoặc chia tọa độ trong shader.

## 3. Ảnh thu nhỏ từ chính model

Bản đồ, túi đồ, chọn nhân vật dùng ảnh chụp model thật: luôn khớp hình trong game, đổi model thì ảnh đổi theo, không thêm file phải tải.

```js
// file: thumbnail.js
import * as THREE from 'three'

/** Dùng chung renderer của game: mở thêm một canvas WebGL dễ vượt giới hạn trên điện thoại. */
export function createThumbnails(renderer, { size = 200, environment = null } = {}) {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(24, 1, 0.01, 1000), sun = new THREE.DirectionalLight('#fff4e0', 2.6)
  scene.environment = environment; sun.position.set(-3, 6, 5); scene.add(sun, new THREE.HemisphereLight('#ffffff', '#777777', 1))
  const waiting = []
  let timer = 0
  function shoot(object) {
    const parent = object.parent, old = { size: renderer.getSize(new THREE.Vector2()), ratio: renderer.getPixelRatio(), target: renderer.getRenderTarget(), color: renderer.getClearColor(new THREE.Color()), alpha: renderer.getClearAlpha(), shadow: renderer.shadowMap.autoUpdate }
    const out = document.createElement('canvas')
    out.width = out.height = size
    try {
      scene.add(object); object.updateMatrixWorld(true)
      const box = new THREE.Box3().setFromObject(object, true), middle = box.getCenter(new THREE.Vector3()), r = Math.max(1e-3, box.getSize(new THREE.Vector3()).length() / 2)
      camera.position.copy(middle).add(new THREE.Vector3(0, 0.42, 1).normalize().multiplyScalar(r / Math.sin(camera.fov * Math.PI / 360)))
      camera.near = r * 0.1; camera.far = r * 20; camera.updateProjectionMatrix(); camera.lookAt(middle)
      renderer.shadowMap.autoUpdate = false; renderer.setRenderTarget(null); renderer.setPixelRatio(1); renderer.setSize(size, size, false); renderer.setClearColor(0, 0); renderer.render(scene, camera)
      out.getContext('2d').drawImage(renderer.domElement, 0, 0) // phải chép ngay trong lượt này, sau đó canvas WebGL bị xóa
    } finally {
      if (parent) parent.add(object); else object.removeFromParent()
      renderer.setPixelRatio(old.ratio); renderer.setSize(old.size.x, old.size.y, false); renderer.setClearColor(old.color, old.alpha); renderer.setRenderTarget(old.target); renderer.shadowMap.autoUpdate = old.shadow
    }
    return out.toDataURL('image/webp', 0.9)
  }
  function next() {
    timer = 0
    if (renderer.getContext().isContextLost()) { timer = setTimeout(next, 1000); return } // ảnh chụp lúc này sẽ trắng
    const job = waiting.shift()
    if (job) { try { job.ok(shoot(job.make())) } catch (e) { job.no(e) } }
    if (waiting.length) timer = setTimeout(next, 60)
  }
  return {
    shoot,
    /** Chụp lần lượt, có nghỉ giữa hai ảnh để màn hình đang mở không khựng. make() dựng vật khi tới lượt. */
    queue: (make) => new Promise((ok, no) => { waiting.push({ make, ok, no }); timer ||= setTimeout(next, 0) }),
    dispose() { clearTimeout(timer); waiting.length = 0 },
  }
}
```

- Renderer tạo với `alpha: true` thì ảnh có nền trong suốt.
- Vẽ xong ảnh phải vẽ lại cảnh game ngay trong khung đó, nếu không màn hình nháy một khung. Tốt nhất chụp ở màn hình chờ hoặc khi mở bản đồ, **không chụp lúc đang chơi**.
- Dựng vật chỉ để chụp thì `dispose()` geometry sau khi chụp.

## 4. Nghiệm thu

1. Đặt nhân vật sau cây, sau nhà, nửa kín nửa hở: nhận ra được, phần hở không bị phủ màu.
2. Chụp cùng một cảnh ở dạng màu và đen trắng, chỉ ra được ô sáng trong cả hai ảnh.
3. So số ô sáng trong hình với trạng thái luật chơi ở ít nhất 3 tình huống.
4. Đếm lại tam giác và draw call theo `h5-performance`.
