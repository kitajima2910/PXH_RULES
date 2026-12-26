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
4. **Dung lượng tải**: game điện thoại tối đa 8 MB model và texture cho lần tải đầu, đo bằng `asset-size.mjs` trong `free-3d-assets`; phần còn lại nạp sau khi vào màn.
5. **Tam giác**: game điện thoại tối đa 300 nghìn tam giác ở khung nặng nhất, tính cả lượt vẽ bóng, trừ khi người dùng đặt mức khác. Vượt thì theo thứ tự: tắt `castShadow` của cỏ và vật ở xa, bớt số bản sao ngoài tầm nhìn, giảm lưới vật lặp lại nhiều nhất. Không đổi sang low-poly.
6. **Verification**: Đo FPS/frame time, `renderer.info.render.calls`, `renderer.info.memory.geometries/textures` thực tế trước và sau khi tối ưu.

## Đo khung nặng nhất

Game web: `pxh engine shot do` mở game, đi một vòng và đếm tam giác ngay từ lệnh vẽ, tính cả bóng đổ, không cần sửa code. Cần Node 22 và Edge hoặc Chrome, và một run của `pxh engine plan`. Vòng đi này chỉ quanh điểm xuất phát; muốn biết chỗ đông vật nhất trong màn thì dùng thêm `frame-budget.js` dưới đây.

`renderer.info` mặc định **không tính lượt vẽ bóng** (Three.js xóa số liệu ngay sau khi vẽ bóng), và khi có hậu kỳ thì chỉ còn số của lượt cuối: cảnh 100 nghìn tam giác có thể báo 1. Hàm này cộng đủ mọi lượt trong một khung và giữ mức cao nhất:

```js
// file: frame-budget.js
/** Gọi `end()` ở cuối mỗi khung, sau mọi lượt vẽ. `report()` trả mức nặng nhất đã gặp. */
export function frameBudget(renderer, maxTriangles = 300000) {
  renderer.info.autoReset = false
  let triangles = 0, calls = 0
  return {
    end() {
      triangles = Math.max(triangles, renderer.info.render.triangles)
      calls = Math.max(calls, renderer.info.render.calls)
      renderer.info.reset()
    },
    report: () => ({ triangles, calls, over: triangles > maxTriangles }),
  }
}
```

**Đo FPS trong cửa sổ thật, không phải trình duyệt chạy ẩn**: bản ẩn cho số cao hơn. Máy tính xách tay thì đo cả lúc máy nóng, sau vài phút chơi. Ghi kèm độ nét khung 3D lúc đo; "60 FPS" ở nửa độ nét không phải là 60 FPS ở đủ nét.

**Cảnh ít chuyển động** (giải đố, theo lượt): đặt `renderer.shadowMap.autoUpdate = false` và chỉ bật `renderer.shadowMap.needsUpdate = true` ở khung có vật đổ bóng di chuyển. Bỏ được cả lượt vẽ bóng khi đứng yên.

**Lần đầu mở chậm**: chụp ảnh thu nhỏ, sinh texture hay tính âm thanh thì làm trong Web Worker hoặc trong màn hình tải, không làm xen lúc đang chơi.

Một góc máy không đủ: đứng ở điểm xuất phát và chỗ đông vật nhất, xoay camera một vòng ở mỗi chỗ rồi mới đọc `report()`. `over` là `true` thì chưa được báo xong.
