---
name: h5-performance
description: >-
  Three.js & H5/Mobile performance engineer for draw calls, GPU memory, texture compression, shadow budgets, and frame pacing. Load for 3D performance optimization.
---

# H5 & Mobile 3D Performance

## Optimization Targets
1. **Draw Calls**: Gom mesh tĩnh, dùng `InstancedMesh` cho lặp lại, tránh tạo geometry/material mới trong render loop.
2. **GPU Memory & Textures**: Giới hạn kích thước texture phù hợp mobile (512–1024px khi đủ nét), dùng KTX2/Basis nếu pipeline hỗ trợ, gọi `.dispose()` khi hủy scene/asset.
3. **Lighting, Shadows & Post-Processing**: Thu hẹp shadow camera frustum, giới hạn số shadow-casting lights, dùng half-res bloom/post-processing và DPR cap (`Math.min(window.devicePixelRatio, 2)`).
4. **Verification**: Đo FPS/frame time, `renderer.info.render.calls`, `renderer.info.memory.geometries/textures` thực tế trước và sau khi tối ưu.
