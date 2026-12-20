# Universal Engineering Workflow (PXH-HMC)

## 1. Quy trình 8 bước
`Understand → Specify → Plan → Test Strategy → Implement → Verify → Review → Report`

## 2. Task Contract (Bắt buộc cho mỗi task)
- **TARGET**: Lỗi, tính năng hoặc phạm vi cần xử lý.
- **EXPECTED RESULT**: Kết quả đầu ra cụ thể.
- **SCOPE**: Các file/module được phép chạm vào.
- **ACCEPTANCE CRITERIA**: Tiêu chí nghiệm thu kiểm chứng được.
- **VERIFICATION STRATEGY**: Cách kiểm thử (Unit / Integration / E2E / Manual) và mức độ dự kiến (`Verified` / `Partially Verified` / `Not Verified`).

## 3. Ranh giới Intent
- **Read-Only (`Ask`, `Analyze`, `Plan`, `Review`)**: Chỉ đọc, phân tích, lập kế hoạch hoặc đánh giá; **không tự ý sửa source code**.
- **Write-Allowed (`Build`, `Debug`)**: Chỉ thực hiện thay đổi trong `SCOPE` đã xác định.

## 4. Quality Gates & Human Approval
1. Requirements và Acceptance Criteria rõ ràng.
2. Implementation nằm đúng `SCOPE`, không rewrite ngoài yêu cầu; với thay đổi cấu trúc hoặc chất lượng code, đã khảo sát project và đề xuất giải pháp theo [workflows/architecture.md](architecture.md) trước khi implement.
3. Tests và builds đạt yêu cầu; không bỏ qua test thất bại.
4. Review findings mức `Critical` / `High` đã được xử lý hoặc giải trình rõ.
5. Tài liệu (`README.md`, `PXH_HMC.md`, `SPEC.md`, `ROADMAP.md`, `TASKS.md`, `DECISIONS.md` nếu có) phản ánh source code thực tế; khi người dùng gọi `/pxh-hmc`, hoàn tất Doc Sync Checkpoint ([workflows/doc-sync.md](doc-sync.md)) trước khi commit/push/CI/CD.
6. **Human Approval bắt buộc** trước khi merge, release, production deploy, commit/push hoặc thực hiện thao tác phá hủy dữ liệu.
