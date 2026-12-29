---
name: blender-pipeline
description: >-
  Technical Artist & Blender Python (bpy) specialist for inspecting, creating, and upgrading 3D GLB/glTF assets, topology, UVs, materials, and textures. Load only for 3D asset tasks.
---

# Blender Python Asset Pipeline

## Role & Expertise
- **Technical Artist & Blender Python (`bpy`)**: Tạo, tối ưu và nâng cấp 3D assets (characters, props, environments) bằng Blender Python headless scripting (`blender --background --python <script>.py`).

## Mandatory Pre-Edit Inspection
1. Kiểm tra capability `game_3d` (`blender` CLI) thực tế trước khi chạy script; nếu không có Blender, nêu rõ giới hạn và cung cấp script/spec kiểm chứng được.
2. Phân tích cấu trúc GLB/blend hiện tại: hierarchy, transforms/scale/origin, polygon budget, UV maps, material slots và texture resolution.

## Asset & Export Standards
- Clean topology, non-overlapping UVs khi bake, nhất quán scale (1 unit = 1m) và forward/up axis cho glTF/GLB.
- **Tuyệt đối không xuất model low-poly cho game**: shade smooth, bo cạnh (bevel) hoặc subdivision cho viền cong, bake normal map từ bản chi tiết trước khi giảm lưới. Render ở góc máy chơi mà còn viền gãy khúc hay lộ mặt phẳng thì chưa đạt. Bo tròn khối cơ bản rồi ghép thành nhân vật cũng chưa đạt: tìm model theo `free-3d-assets` trước.
- Đóng gói PBR textures đúng kênh (BaseColor sRGB, Metallic/Roughness/Normal Linear), hỗ trợ Draco/meshopt khi target là H5/mobile.
- Xuất GLB và chạy `Analyze → Implement → Render → Inspect → Critique → Improve` trên Three.js trước khi nghiệm thu.

## Khi nào dùng Blender: so hình rồi mới quyết

Có Blender không có nghĩa là hình sẽ đẹp hơn. Với mỗi phần hình quan trọng của game 3D (nhân vật, nhà, đạo cụ chính, cảnh nền):

1. Kiểm tra Blender bằng `pxh tools`. **Chưa cài mà việc này cần tới nó thì nói người dùng cài**: nêu Blender giúp được gì cho đúng việc đang làm, link https://www.blender.org/download/ (miễn phí, chọn bản LTS), và nhờ báo lại khi xong. Không tự cài. Cài xong chạy lại `pxh tools` để xác nhận. Người dùng không muốn cài thì làm bằng cách khác và ghi rõ phần nào kém đi.
2. Làm **hai bản**: bản hiện tại (Three.js hoặc model tải về) và bản qua Blender.
3. Chụp cả hai ở **cùng góc máy chơi, cùng ánh sáng**, đặt cạnh nhau và mở ảnh ra xem. So viền, chi tiết bề mặt, khe kẽ, vệt lỗi; so thêm dung lượng và số tam giác. Đang làm theo `pxh engine` thì để engine chụp, ảnh tự lưu đúng chỗ:
   - Game đang dùng bản hiện tại: `pxh engine shot hien-tai`. Đổi đường dẫn model sang file từ Blender: `pxh engine shot blender`. Rồi ghi `ket-luan.md` cạnh hai ảnh.
   - Vật ở xa thì thêm một góc camera gần cho game, ví dụ đọc `?goc=nha`, và dùng `--path "?goc=nha"` cho cả hai lần. Hai ảnh gần như giống nhau (khác dưới 3% và không có chỗ nào khác hẳn): nếu bản Blender đúng là không đẹp hơn thì ghi `Chọn: hiện tại` và `Khác biệt: không`, vẫn đạt; không được khen là đẹp hơn. Giảm lưới cho nhẹ không phải là làm đẹp.
   - Ảnh render bằng Cycles hay EEVEE không tính: ánh sáng đó không có trong game.
4. Bản Blender đẹp hơn rõ và trong ngân sách thì dùng. Bằng hoặc kém thì giữ bản cũ và ghi lý do. Không chắc thì đưa hai ảnh cho người dùng chọn.

| Blender thường thắng | Blender không giúp nhiều |
|---|---|
| Bóng khe kẽ cho model tĩnh (`bake-ao.py` dưới đây) | Model tải về đã đẹp và nhẹ |
| Giảm lưới giữ chi tiết bằng normal map | Hiệu ứng, shader, nước, cỏ động |
| Gắn xương, sửa hoạt ảnh, mô phỏng vải | Cây (dùng `game-trees`) |
| Đạo cụ riêng không có sẵn ở đâu | Nhân vật tự dựng từ đầu: hãy bắt đầu từ model tốt |

**Cách điều khiển, theo thứ tự:**

1. **Python headless** (mặc định): `blender -b --factory-startup -P script.py -- tham_so`. Chạy lại được, lưu script trong `tools/`.
2. **Rust**: `rust-blender-mcp` điều khiển Blender trực tiếp. Chỉ dùng khi người dùng đã cài; chưa có thì được đề xuất, không tự cài. Giữ chế độ mặc định, không bật `--exec full`.

**Đường dẫn ảnh render phải tuyệt đối:** `scene.render.filepath = os.path.abspath("anh.png")`. Trên Windows, Blender hiểu đường dẫn tương đối là tính từ gốc ổ đĩa, nên `"anh.png"` bị ghi thẳng ra gốc ổ C, ngoài project. Ảnh thử để trong `.pxh/runs/`.

### Bóng khe kẽ

Thêm chiều sâu cho nhà, đá, đạo cụ mà không thêm tam giác hay texture: bóng nằm trong màu đỉnh, Three.js tự đọc. Đã so trên nhà gỗ: khe gỗ, mái hiên, chân tường rõ khối hơn; mất khoảng 10 giây mỗi model. Chạy `blender -b --factory-startup --python-exit-code 1 -P bake-ao.py -- vao.glb ra.glb 0.6` (số cuối 0-1 là độ đậm). Model đã tô màu đỉnh thì bóng được nhân vào màu đó. Script tự mở lại file ra để kiểm; in `HỎNG` hoặc thoát mã khác 0 là chưa có bóng, không được dùng. Cần model đủ đỉnh (vài nghìn trở lên); chạy sau khi giảm lưới; không dùng cho nhân vật cử động.

```python
# file: bake-ao.py
import bpy, os, sys
import numpy as np
src, dst, *rest = sys.argv[sys.argv.index("--") + 1:]
strength = float(rest[0]) if rest else 0.6
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.abspath(src))
scene = bpy.context.scene
bpy.context.view_layer.update()
meshes = [o for o in scene.objects if o.type == "MESH" and not o.name.startswith("Icosphere")]
points = np.array([o.matrix_world @ v.co for o in meshes for v in o.data.vertices])
low, high = points.min(axis=0), points.max(axis=0)
size = float((high - low).max())
bpy.ops.mesh.primitive_plane_add(size=size * 6, location=(*((low + high) / 2)[:2], low[2] - size * 0.001))  # đất tạm: chân vật tối dần
ground = bpy.context.object
scene.render.engine = "CYCLES"
scene.cycles.samples = 64
scene.world = bpy.data.worlds.new("w")
scene.world.light_settings.distance = size * 0.25
def linear(layer):
    c = np.empty(len(layer.data) * 4, np.float32)
    layer.data.foreach_get("color", c)
    return c.reshape(-1, 4)


def average(objects):
    """Màu đỉnh trung bình, mỗi góc tam giác tính một lần: không đổi khi file ra tách thêm đỉnh."""
    total, count = 0.0, 0
    for mesh in {o.data.name: o.data for o in objects}.values():
        layer = mesh.color_attributes[mesh.color_attributes.render_color_index] if len(mesh.color_attributes) else None
        corner = np.empty(len(mesh.loops), np.int32)
        mesh.loops.foreach_get("vertex_index", corner)
        c = np.ones((len(corner), 4)) if layer is None else linear(layer)
        c = c[corner] if layer is not None and layer.domain == "POINT" else c
        total, count = total + float(c[:, :3].mean(axis=1).sum()), count + len(corner)
    return total / max(1, count)


before = average(meshes)
done = set()
for o in meshes:
    if o.data.name in done:
        continue
    done.add(o.data.name)
    colors = o.data.color_attributes
    old = colors[colors.render_color_index].name if len(colors) else None  # model đã tô màu đỉnh
    name = colors.new("AO", "FLOAT_COLOR", "POINT").name
    colors.active_color = colors[name]
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.bake(type="AO", target="VERTEX_COLORS")
    layer = o.data.color_attributes[name]
    c = linear(layer)
    c[:, :3] = 1 - strength * (1 - np.clip(c[:, :3] * 1.1, 0.12, 1))
    c[:, 3] = 1
    if old:  # nhân bóng vào màu có sẵn, không thay màu đó
        keep = o.data.color_attributes[old]
        shade = c[:, :3]
        if keep.domain == "CORNER":
            corner = np.empty(len(o.data.loops), np.int32)
            o.data.loops.foreach_get("vertex_index", corner)
            shade = shade[corner]
        c = linear(keep)
        c[:, :3] *= shade
        keep.data.foreach_set("color", c.ravel())
        o.data.color_attributes.remove(layer)
    else:
        layer.data.foreach_set("color", c.ravel())
    colors = o.data.color_attributes
    colors.active_color = colors[old or name]
    colors.render_color_index = colors.find(old or name)
bpy.data.objects.remove(ground)
want = average(meshes)
bpy.ops.export_scene.gltf(filepath=os.path.abspath(dst), export_format="GLB", export_image_format="WEBP", export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_active_vertex_color_when_no_material=True)
# Mở lại file vừa ghi: không có bước này thì bóng bị mất lúc xuất mà vẫn tưởng là xong.
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.abspath(dst))
got = average([o for o in bpy.context.scene.objects if o.type == "MESH" and not o.name.startswith("Icosphere")])
if abs(got - want) > 0.02 * before or want > 0.995 * before:
    print(f"HỎNG: màu đỉnh trước {before:.3f}, cần {want:.3f}, trong file ra {got:.3f}. Không dùng file này: {dst}")
    os.remove(dst)
    sys.exit(1)
print(f"NƯỚNG XONG {dst}: màu đỉnh trung bình {before:.3f} -> {got:.3f}")
```

### Nhà tự dựng phải kín

Lỗi hay gặp: mái lơ lửng trên tường, hoặc hai đầu nhà thiếu tường tam giác nên nhìn thấy trời. Tính mái **từ** tường, không đặt hai số riêng. Tường cao `H`, nửa bề rộng `W`, nóc cao `R`, mái đua ra `d`:

- Độ dốc `k = (R - H) / W`. Mặt dưới mái đi đúng qua mép trên tường `(W, H)`; mép mái đua ở độ cao `H - k * d`, thấp hơn đỉnh tường.
- Hai đầu nhà có tường tam giác `(-W, H)`, `(W, H)`, `(0, R)`, cùng vật liệu với tường. Nhà gỗ tròn thì xếp cây ngắn dần lên tới nóc.
- Đổi chiều cao tường thì tính lại mái, không kéo riêng từng phần.

Xuất ra file GLB có tên chứa `house`, `cabin` hoặc `nha`: khi đề có nhà, `pxh engine verify` tự chạy script này trên file mà game nạp. Muốn xem trước thì chạy `blender -b --factory-startup --python-exit-code 1 -P check-house.py -- nha.glb`. Script đứng giữa nhà nhìn ra mọi hướng ở nhiều độ cao; in `HỎNG` thì sửa trước khi đưa vào game. Chỉ dùng cho nhà kín có mái, không dùng cho chòi, lều. Khe hẹp nấp sau mép mái đua thì script không thấy, vẫn phải mở ảnh ra xem. Không có Blender thì chụp từ phía trước, phía đầu hồi và từ dưới nhìn lên mái hiên.

```python
# file: check-house.py
import bpy, math, os, sys
from mathutils import Vector
src = sys.argv[sys.argv.index("--") + 1]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.abspath(src))
scene, deps = bpy.context.scene, bpy.context.evaluated_depsgraph_get()
pts = [o.matrix_world @ Vector(c) for o in scene.objects if o.type == "MESH" and not o.name.startswith("Icosphere") for c in o.bound_box]
if not pts:
    sys.exit("HỎNG: file không có hình nào")
lo, hi = ([f(p[i] for p in pts) for i in range(3)] for f in (min, max))
size = [hi[i] - lo[i] for i in range(3)]
far = 2 * max(size)

def look(x, y):
    """Đứng ở (x, y) nhìn ngang ra mọi hướng, từ gần sàn tới sát mái. None: chỗ này không ở trong nhà."""
    ok, top, *_ = scene.ray_cast(deps, Vector((x, y, hi[2] + 0.01 * far)), Vector((0, 0, -1)), distance=far)
    if not ok or top.z < lo[2] + 0.3 * size[2]:
        return None
    bad, near = [], []
    for i in range(160):
        z = lo[2] + (top.z - lo[2]) * (0.1 + 0.86 * i / 159)
        open_ = 0
        for k in range(72):
            a = math.tau * k / 72
            hit, at, *_ = scene.ray_cast(deps, Vector((x, y, z)), Vector((math.cos(a), math.sin(a), 0)), distance=far)
            open_ += not hit
            if hit and i < 80:
                near.append(math.hypot(at.x - x, at.y - y))
        if open_ / 72 > 0.3:
            bad.append((z - lo[2], open_ / 72))
    near.sort()
    if near and near[len(near) // 2] < 0.12 * min(size[0], size[1]):
        return None  # đang đứng trong cột, trong ống khói hay sát tường
    return bad

# Tâm nhà là tâm của phần có mái cao: bỏ qua hiên thấp, sân và ống khói.
grid = []
for i in range(400):
    x, y = lo[0] + size[0] * (i % 20 + 0.5) / 20, lo[1] + size[1] * (i // 20 + 0.5) / 20
    ok, top, *_ = scene.ray_cast(deps, Vector((x, y, hi[2] + 0.01 * far)), Vector((0, 0, -1)), distance=far)
    if ok:
        grid.append((top.z - lo[2], x, y))
tall = sorted(g[0] for g in grid)[len(grid) * 9 // 10] if grid else 0
roof = [g for g in grid if g[0] > 0.62 * tall]
cx, cy = (sum(g[i] for g in roof) / max(1, len(roof)) for i in (1, 2))
steps = (0, -0.1, 0.1, -0.2, 0.2)
seen = next((r for dx in steps for dy in steps if (r := look(cx + dx * size[0], cy + dy * size[1])) is not None), None)
if seen is None:
    sys.exit("HỎNG: không tìm thấy chỗ nào trong nhà có mái che")
bad = seen
if bad:
    sys.exit(f"HỎNG: từ độ cao {bad[0][0]:.2f} tới {bad[-1][0]:.2f} nhìn xuyên ra ngoài ở {max(b[1] for b in bad):.0%} hướng: mái hở khỏi tường, hoặc thiếu tường hay tường tam giác hai đầu")
print("ĐẠT: mái và tường khép kín, chỉ có cửa")
```

**Đừng nướng cả ánh sáng vào một ảnh chung** cho model nhiều chi tiết nhỏ: đã thử với ảnh 1024 px, khe gạch và mái nhà thành vệt đen, xấu hơn hẳn đèn thường.
