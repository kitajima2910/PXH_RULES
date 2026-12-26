# PXH-HMC Game & 3D Rules

- Xác định rõ engine thực tế (Godot, Unity, Unreal, Three.js/WebGL) và phân tích source code, GLB assets, geometry, UVs, materials, textures, lighting, rendering pipeline trước khi sửa.
- Tách biệt logic gameplay, state, asset pipeline và render loop; bảo toàn kiến trúc và visual direction hiện tại.
- Nạp lazy các specialist skills khi làm Three.js/3D: `threejs-game-artist`, `blender-pipeline`, `threejs-visual-qa`, `h5-performance`, `free-3d-assets` (model 3D miễn phí được phép kinh doanh; phải qua cổng giấy phép trước khi tải), `web-game-gameplay` (vòng lặp, điều khiển, bot kiểm thử, cổng từng mốc), `stylized-vfx` (hiệu ứng), `puzzle-levels` (màn giải đố và bộ giải), `offline-pwa` (chơi khi mất mạng), `game-video` (trailer), `microsoft-store` (nộp lên Store).
- **TUYỆT ĐỐI KHÔNG dùng low-poly để làm game**: không tải, không tự dựng, không đề xuất, cả nhân vật, đồ vật lẫn cảnh nền.
  - Low-poly là **hình nhìn thấy ở góc máy chơi**: viền gãy khúc, mặt phẳng lộ từng tam giác (`flatShading`), khối hộp/nón/cầu ghép lại làm sản phẩm, mảng màu phẳng không có texture hay chi tiết bề mặt. Không xét theo số tam giác.
  - Vẫn được và nên giảm lưới để chạy nhanh, miễn là viền còn cong mịn, có normal mượt, texture hoặc normal map giữ chi tiết. LOD ở xa được dùng khi nhìn không ra.
  - **Khối cơ bản đã bo tròn vẫn là không đạt**: nhân vật ghép từ khối cầu, bầu dục, con nhộng; cây là nón mịn chồng lên nhau; nhà là khối hộp bo cạnh. Nhân vật phải là một thân liền có tay, mặt, quần áo nhận ra được.
  - Chỉ được nói "không có model phù hợp" sau khi đã thật sự tìm theo `free-3d-assets` với ít nhất 3 từ khóa ở 2 nguồn, và liệt kê từ khóa đã thử.
  - Cây tả thực: làm theo skill `game-trees`; cây hoạt hình: lấy ở Grab3D.
  - Khối xám chỉ để thử luật chơi, phải thay hết trước khi nghiệm thu hình ảnh.
  - Không tìm được model đạt thì báo người dùng, không lấy low-poly thay tạm. Project đang có sẵn low-poly: liệt kê ra và hỏi trước khi thay. Chỉ người dùng mới được bỏ quy tắc này.
- **Không báo đạt bằng `renderer.info` mặc định của Three.js**: nó không tính bóng đổ, có hậu kỳ thì chỉ còn lượt vẽ cuối. Lệnh đo có sẵn trong project mà đọc số này thì sửa lại theo `frame-budget.js` trước khi tin.
- **Xem dung lượng trước khi tải model**; file trên 30 MB thì không tải, chọn model khác.
- **Game chạy trên điện thoại: model và texture tải lần đầu tối đa 8 MB, khung nặng nhất tối đa 300 nghìn tam giác tính cả bóng đổ**, trừ khi người dùng đặt mức khác. Đo bằng `asset-size.mjs` trong `free-3d-assets` và `frame-budget.js` trong `h5-performance` trước khi báo xong; vượt thì xử lý file nặng nhất trước (đồ vật: thu nhỏ texture; nhân vật: giảm lưới), không đổi sang low-poly.
- Hai mục dưới đây luôn là một phần của yêu cầu khi làm game mới, cảnh, nhân vật hay cách chơi, kể cả khi người dùng không nhắc tới. Engine gắn check cho cả hai; chỉ người dùng mới được bỏ.
- **Game phải có âm thanh, dùng file `.mp3`**, làm theo skill `game-audio`: nhạc nền, môi trường, hành động chính, giao diện. Nguồn: tiếng CC0 AI tự tải, tiếng tự tổng hợp, hoặc file người dùng tải từ trang miễn phí như [Pixabay](https://pixabay.com/sound-effects/) (AI đưa link và tên file cần lưu, không tự tải vì trang chặn). Game điện thoại: tiếng tải lần đầu tối đa 3 MB. AI không nghe được nên phải nhờ người dùng nghe duyệt.
- **Game 3D: thử Blender và so hình.** Kiểm tra bằng `pxh tools`; cần mà chưa cài thì nói người dùng cài từ https://www.blender.org/download/, không tự cài. Có Blender thì làm thêm một bản qua Blender headless (script Python; `rust-blender-mcp` nếu người dùng đã cài), chụp hai bản cùng góc máy. Đẹp hơn và trong ngân sách thì dùng, không thì giữ bản cũ. Chi tiết trong `blender-pipeline`.
- Tuân thủ quy trình `Analyze → Implement → Render → Inspect → Critique → Improve` và bắt buộc kiểm chứng hình ảnh thực tế (không tuyên bố đạt nếu chưa render và kiểm tra).
