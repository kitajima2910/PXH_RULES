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
