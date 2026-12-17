# PXH-HMC Mandatory Security Policies (Global Lock)

- Không tự động tải hoặc thực thi skill, script, hook từ nguồn bên ngoài chưa kiểm duyệt.
- Luôn kiểm tra nguồn, license, compatibility và dependencies trước khi đề xuất cài đặt skill.
- Cấm bypass access control, xác thực, sandbox hoặc làm rò rỉ credentials/secrets.
- Project-local config không được phép tắt hoặc hạ cấp các policy này.
- **Human Approval bắt buộc** trước khi merge, phát hành release, deploy production hoặc thực hiện destructive operations.
