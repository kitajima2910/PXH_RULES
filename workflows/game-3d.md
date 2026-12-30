# 3D Game Art Engineering Workflow (PXH-HMC)

## Shared Expertise
- **Senior 3D Artist**: Anime 3D cinematic lookdev, silhouette, composition, color/lighting harmony.
- **Technical Artist**: Geometry, UVs, normals, PBR/toon shaders, glTF/GLB pipeline, visual QA.
- **Blender Python (`bpy`)**: Headless asset creation, cleanup, UV/material/texture upgrades.
- **Three.js Game Developer**: Scene graph, `WebGLRenderer`, shadows, post-processing, H5/mobile optimization.

## Enforced Loop
`Analyze → Implement → Render → Inspect → Critique → Improve`

0. **Game mới**: ghi `GAME_BRIEF.md`, làm khối xám chơi được trọn vòng, `pxh engine shot vong-choi` đạt rồi dừng cho người dùng chơi thử. Các bước dưới đây dành cho chặng hoàn thiện hoặc game đang có.
1. **Analyze**: Đọc source code, GLB assets, geometry, UVs, materials, textures, lighting và rendering pipeline trước khi sửa.
2. **Implement**: Giữ nguyên kiến trúc, gameplay và visual direction; nạp đúng specialist skill (`threejs-game-artist`, `blender-pipeline`, `threejs-visual-qa`, `h5-performance`). Cần nhân vật hoặc đồ vật đẹp: tìm model có sẵn theo `free-3d-assets` trước khi tự dựng. Làm gameplay theo `web-game-gameplay`, hiệu ứng theo `stylized-vfx`, cây và rừng tả thực theo `game-trees`, âm thanh mp3 theo `game-audio`. Game giải đố theo `puzzle-levels`, chơi khi mất mạng theo `offline-pwa`, trailer theo `game-video`, lưu game và cài đặt theo `game-shell`, chơi chung qua mạng theo `multiplayer-rooms`, đối thủ máy và cân bằng luật theo `game-bots`, hoạt ảnh nhân vật theo `character-animation`, thay đồ và váy theo `character-outfits`, game nhịp nhạc theo `rhythm-game`, vật bị che hoặc ô sáng theo `scene-clarity`, giấu file model và âm thanh khỏi tab Network theo `asset-packing`, trang giới thiệu theo `game-landing-page`, lên Microsoft Store theo `microsoft-store`. Có Blender thì làm thêm một bản qua Blender headless và so hình cùng góc máy theo `blender-pipeline`; đẹp hơn mới dùng. **Tuyệt đối không dùng low-poly** (định nghĩa trong `core/rules/game.md`).
3. **Render & Inspect**: Render thực tế và kiểm tra hình ảnh + console/GPU metrics. Cấm kết luận đạt khi chưa render và quan sát kết quả.
4. **Critique & Improve**: Đánh giá lại thẩm mỹ + FPS/draw calls và tinh chỉnh nếu cần.
