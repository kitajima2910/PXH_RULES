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
3. Chụp cả hai ở **cùng góc máy chơi, cùng ánh sáng**, đặt cạnh nhau và mở ảnh ra xem. So viền, chi tiết bề mặt, khe kẽ, vệt lỗi; so thêm dung lượng và số tam giác. Engine có in thư mục `...-so-hinh/` thì lưu `hien-tai.png`, `blender.png` và `ket-luan.md` vào đó.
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

### Bóng khe kẽ

Thêm chiều sâu cho nhà, đá, đạo cụ mà không thêm tam giác hay texture: bóng nằm trong màu đỉnh, Three.js tự đọc. Đã so trên nhà gỗ: khe gỗ, mái hiên, chân tường rõ khối hơn; mất khoảng 10 giây mỗi model. Chạy `blender -b --factory-startup -P bake-ao.py -- vao.glb ra.glb 0.6` (số cuối 0-1 là độ đậm). Cần model đủ đỉnh (vài nghìn trở lên); chạy sau khi giảm lưới; không dùng cho nhân vật cử động.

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
done = set()
for o in meshes:
    if o.data.name in done:
        continue
    done.add(o.data.name)
    layer = o.data.color_attributes.new("AO", "BYTE_COLOR", "POINT")
    o.data.color_attributes.active_color = layer
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.bake(type="AO", target="VERTEX_COLORS")
    c = np.empty(len(layer.data) * 4, np.float32)
    layer.data.foreach_get("color", c)
    c = c.reshape(-1, 4)
    c[:, :3] = 1 - strength * (1 - np.clip(c[:, :3] * 1.1, 0.12, 1))
    c[:, 3] = 1
    layer.data.foreach_set("color", c.ravel())
bpy.data.objects.remove(ground)
bpy.ops.export_scene.gltf(filepath=os.path.abspath(dst), export_format="GLB", export_image_format="WEBP", export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_active_vertex_color_when_no_material=True)
print("NƯỚNG XONG", dst)
```

**Đừng nướng cả ánh sáng vào một ảnh chung** cho model nhiều chi tiết nhỏ: đã thử với ảnh 1024 px, khe gạch và mái nhà thành vệt đen, xấu hơn hẳn đèn thường.
