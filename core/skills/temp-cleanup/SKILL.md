---
name: temp-cleanup
description: >-
  Dọn đồ tạm mà vibe coding để lại (Temp, CLAUDE-TEMP, project thử, hồ sơ trình duyệt tự động) để máy nhẹ và mở máy nhanh hơn: đếm trước, hỏi rồi mới xóa, không đụng đồ đang dùng hay repo chưa push, đặt lịch dọn hằng tuần. Dùng khi máy chạy chậm, đăng nhập Windows lâu, ổ đĩa đầy sau thời gian làm việc với AI.
---

# Dọn đồ tạm của vibe coding

Mỗi lần AI chạy thử, máy có thêm project mẫu, `node_modules`, hồ sơ Edge/Chrome của Puppeteer, bản build. Hàng trăm nghìn file nhỏ như vậy trong Temp có thể làm đăng nhập Windows chậm hẳn. **Số file quan trọng hơn dung lượng.**

Xóa là không lấy lại được. Thứ tự bắt buộc: **đếm → đưa bảng cho người dùng → được đồng ý → xóa → báo lại**.

## 1. Lệnh có sẵn: `pxh clean`

```
pxh clean                    # chỉ đếm, in bảng và một mã ở cuối
pxh clean --delete <mã>      # chỉ sau khi người dùng xem bảng và đồng ý
```

- Tự tìm Temp của hệ thống và thư mục tạm của Claude Code. Chỗ khác thì thêm `--root "<đường dẫn>"`; tên thư mục phải là temp hoặc tmp.
- Tự giữ lại: thứ có file mới hơn 7 ngày, thư mục đang mở, chương trình đang chạy, repo git chưa commit hoặc chưa push, liên kết. Gặp junction thì chỉ gỡ liên kết, không xóa đầu kia.
- Mã gắn với đúng danh sách đã in. Danh sách đổi thì lệnh không xóa mà in bảng mới: đưa người dùng xem lại.
- Đồ thử mà chính phiên này vừa tạo: `pxh clean --days 0 --only "ten-du-an-thu-*"`.
- Repo chưa lưu: hỏi người dùng từng cái. Chỉ dùng `--include-repos` khi họ đã đồng ý bỏ, kèm `--only` đúng tên.

**Không tự viết lệnh hay script xóa thay cho `pxh clean`.** Đã đo thật: `Remove-Item -Recurse`, `rm -rf` trên cả thư mục Temp làm mất repo chưa commit và xóa dở thư mục đang mở. Máy báo không có lệnh `clean` thì `pxh` đã cũ: nhờ người dùng cập nhật.

## 2. Ngoài phạm vi

- Không tự xóa `node_modules` của project thật, Downloads, thùng rác, cache của npm/cargo/pip, registry; không dùng phần mềm "tăng tốc máy".
- Không tắt chương trình của người dùng để xóa cho được. Thư mục đang bị giữ thì để lần sau.

## 3. Để không đầy lại

1. **Dọn khi xong việc.** Phiên tạo gì thì phiên đó xóa. Script mở trình duyệt phải đóng trong `finally`; bị ngắt giữa chừng thì hồ sơ `puppeteer_dev_chrome_profile-*` còn nằm lại. Test tự xóa thư mục tạm cả khi thất bại.
2. **Chỗ tạm riêng cho Claude Code** (hỏi trước, vì sửa cấu hình của người dùng): trong `settings.json` của người dùng, đặt `"env": { "CLAUDE_CODE_TMPDIR": "<ổ đĩa>:/CLAUDE-TEMP" }`.
3. **Lịch hằng tuần trên Windows** (hỏi trước, và chạy tay `pxh clean` một lần cho người dùng xem). Không có ai xem bảng nên mã là `tu-dong`; **chỉ dùng `tu-dong` trong lịch, không dùng để bỏ qua bước hỏi**:

```powershell
$pxh = (Get-Command pxh).Source
$do = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -Command `"& '$pxh' clean --delete tu-dong`""
$when = New-ScheduledTaskTrigger -Weekly -DaysOfWeek Sunday -At 12pm
$set = New-ScheduledTaskSettingsSet -StartWhenAvailable -ExecutionTimeLimit (New-TimeSpan -Hours 1)
Register-ScheduledTask -TaskName 'Clean-Temp-Weekly' -Action $do -Trigger $when -Settings $set
```

Không đặt lịch lúc đăng nhập: chính nó sẽ làm mở máy chậm. Gỡ: `Unregister-ScheduledTask -TaskName 'Clean-Temp-Weekly'`. Máy đã có tác vụ dọn thì xem nó dọn những đâu trước, đừng thêm cái thứ hai.

## 4. Báo cáo

- Nêu số file và dung lượng đã xóa, những gì được giữ kèm lý do.
- Không hứa "mở máy nhanh hơn X giây" khi chưa đo. Nhờ người dùng khởi động lại và bấm giờ từ lúc nhập mật khẩu tới lúc dùng được.
- Dọn rồi mà vẫn chậm thì nguyên nhân ở chỗ khác: xem Task Manager > Startup apps, dung lượng trống của ổ hệ thống, Windows Update đang chạy. Chỉ liệt kê, để người dùng quyết định tắt gì.
