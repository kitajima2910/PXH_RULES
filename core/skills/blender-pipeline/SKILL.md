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
