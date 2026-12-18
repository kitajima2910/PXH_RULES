---
name: threejs-visual-qa
description: >-
  Visual QA engineer for Three.js 3D scenes: mandatory rendering, screenshot inspection, lighting/shadow/material critique, and WebGL error checks. Load for 3D visual verification.
---

# Three.js Visual QA

## Core Rule (Non-Negotiable)
- **Không bao giờ tuyên bố kiểm tra hình ảnh thành công nếu chưa render và quan sát kết quả thực tế.**
- Nếu môi trường thiếu `browser_qa` (Playwright/headless browser), phải phân loại `Partially Verified` hoặc `Not Verified` và nêu rõ giới hạn.

## Workflow: `Analyze → Implement → Render → Inspect → Critique → Improve`
1. **Render**: Chạy app/scene thực tế và chụp screenshot ở các góc camera chính (hero shot, close-up material/face, shadow contact, mobile viewport).
2. **Inspect**: Kiểm tra WebGL console errors/warnings, shader compile errors, z-fighting, normal flip, shadow acne/peter-panning, overexposed bloom và tone mapping.
3. **Critique & Improve**: Đánh giá độ sắc nét anime 3D cinematic, tách lớp foreground/background, rim light và độ đọc silhouette; lặp lại vòng cải tiến nếu chưa đạt.
