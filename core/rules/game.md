# PXH-HMC Game & 3D Rules

- Xác định rõ engine thực tế (Godot, Unity, Unreal, Three.js/WebGL) và phân tích source code, GLB assets, geometry, UVs, materials, textures, lighting, rendering pipeline trước khi sửa.
- Tách biệt logic gameplay, state, asset pipeline và render loop; bảo toàn kiến trúc và visual direction hiện tại.
- Nạp lazy các specialist skills khi làm Three.js/3D: `threejs-game-artist`, `blender-pipeline`, `threejs-visual-qa`, `h5-performance`, `free-3d-assets` (model 3D miễn phí được phép kinh doanh; phải qua cổng giấy phép trước khi tải), `web-game-gameplay` (vòng lặp, điều khiển, bot kiểm thử, cổng từng mốc), `stylized-vfx` (hiệu ứng).
- **TUYỆT ĐỐI KHÔNG dùng low-poly để làm game**: không tải, không tự dựng, không đề xuất, cả nhân vật, đồ vật lẫn cảnh nền.
  - Low-poly là **hình nhìn thấy ở góc máy chơi**: viền gãy khúc, mặt phẳng lộ từng tam giác (`flatShading`), khối hộp/nón/cầu ghép lại làm sản phẩm, mảng màu phẳng không có texture hay chi tiết bề mặt. Không xét theo số tam giác.
  - Vẫn được và nên giảm lưới để chạy nhanh, miễn là viền còn cong mịn, có normal mượt, texture hoặc normal map giữ chi tiết. LOD ở xa được dùng khi nhìn không ra.
  - Khối xám chỉ để thử luật chơi, phải thay hết trước khi nghiệm thu hình ảnh.
  - Không tìm được model đạt thì báo người dùng, không lấy low-poly thay tạm. Project đang có sẵn low-poly: liệt kê ra và hỏi trước khi thay. Chỉ người dùng mới được bỏ quy tắc này.
- Tuân thủ quy trình `Analyze → Implement → Render → Inspect → Critique → Improve` và bắt buộc kiểm chứng hình ảnh thực tế (không tuyên bố đạt nếu chưa render và kiểm tra).
