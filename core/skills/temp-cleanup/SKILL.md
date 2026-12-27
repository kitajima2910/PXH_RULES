---
name: temp-cleanup
description: >-
  Dọn đồ tạm mà vibe coding để lại (Temp, CLAUDE-TEMP, project thử, hồ sơ trình duyệt tự động) để máy nhẹ và mở máy nhanh hơn: đếm trước, hỏi rồi mới xóa, không đụng đồ đang dùng hay repo chưa push, đặt lịch dọn hằng tuần. Dùng khi máy chạy chậm, đăng nhập Windows lâu, ổ đĩa đầy sau thời gian làm việc với AI.
---

# Dọn đồ tạm của vibe coding

Mỗi lần AI chạy thử, máy có thêm project mẫu, `node_modules`, hồ sơ Edge/Chrome của Puppeteer, bản build. Hàng trăm nghìn file nhỏ như vậy trong Temp có thể làm đăng nhập Windows chậm hẳn. **Số file quan trọng hơn dung lượng.**

Xóa là không lấy lại được. Thứ tự bắt buộc: **đếm → đưa bảng cho người dùng → được đồng ý → xóa → đếm lại**.

## 1. Quy tắc

- Lần đầu luôn chạy không có `-Delete`. Người dùng nói "dọn đi" khi chưa thấy bảng thì vẫn đưa bảng trước.
- Chỉ dọn thư mục tạm. **Không** tự xóa `node_modules` của project thật, Downloads, thùng rác, cache của npm/cargo/pip, registry; cũng không dùng phần mềm "tăng tốc máy".
- Không tắt chương trình của người dùng để xóa cho được. File đang bị giữ thì bỏ qua, lần sau dọn tiếp.
- Không xóa bằng `Remove-Item -Recurse` trên cây lạ: PowerShell 5.1 có thể đi xuyên junction (pnpm, `npm link`) và xóa cả thư mục thật ở đầu kia. Script dưới dùng `rd`, chỉ gỡ liên kết.
- Repo git còn thay đổi hoặc chưa push được giữ lại. Hỏi người dùng từng cái.

## 2. Script cho Windows

Lưu vào thư mục tạm của phiên (hoặc nơi người dùng chọn nếu đặt lịch, mục 4). Chữ trong script không dấu là cố ý: PowerShell 5.1 đọc sai file UTF-8 không có BOM.

```powershell
# file: clean-temp.ps1
# Mac dinh chi liet ke. Chi xoa khi co -Delete.
param(
  [string[]]$Root,                              # mac dinh: TEMP, CLAUDE_CODE_TMPDIR, CLAUDE-TEMP
  [ValidateRange(0, 3650)][int]$Days = 7,       # giu moi thu co file moi hon so ngay nay
  [string[]]$Only,                              # chi nhung ten khop, vi du 'puppeteer_*,msedge_*'
  [switch]$IncludeRepos,                        # xoa ca repo con thay doi hoac chua push
  [switch]$Delete
)
$Root = @($Root -split ',' | Where-Object { $_ }); $Only = @($Only -split ',' | Where-Object { $_ })
if ($Days -eq 0 -and -not $Only) { Write-Output 'LOI: -Days 0 phai di kem -Only de khong xoa do dang dung.'; exit 2 }
if (-not $Root) { $Root = @($env:TEMP, "$env:LOCALAPPDATA\Temp", $env:CLAUDE_CODE_TMPDIR, "$env:SystemDrive\CLAUDE-TEMP") | Where-Object { $_ -and (Test-Path -LiteralPath $_) } }
$cut = (Get-Date).AddDays(-$Days)
$running = (Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID } | ForEach-Object { "$($_.CommandLine)" }) -join "`n"
# Dong lenh dang chay co nhac toi muc nay: nam trong duong dan, hoac la ma phien.
function Test-Running($i) {
  if ($i.Name -match '^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$' -and $running.Contains($i.Name)) { return $true }
  $running.Contains("\$($i.Name)") -or $running.Contains("/$($i.Name)")
}
function Test-Link($i) { [bool]($i.Attributes -band [IO.FileAttributes]::ReparsePoint) }

# Dem file, dung luong, moc moi nhat va tim repo. Khong di theo lien ket.
function Measure-Item($Item) {
  $r = [pscustomobject]@{ Files = 0; Bytes = [long]0; Newest = $Item.LastWriteTime; Repos = @(); Error = $false }
  if ($Item.CreationTime -gt $r.Newest) { $r.Newest = $Item.CreationTime }
  if ($Item -isnot [IO.DirectoryInfo]) { $r.Files = 1; $r.Bytes = $Item.Length; return $r }
  $stack = New-Object 'Collections.Generic.Stack[IO.DirectoryInfo]'; $stack.Push($Item)
  while ($stack.Count) {
    $d = $stack.Pop()
    try {
      foreach ($i in $d.EnumerateFileSystemInfos()) {
        if ($i.LastWriteTime -gt $r.Newest) { $r.Newest = $i.LastWriteTime }
        if ($i.CreationTime -gt $r.Newest) { $r.Newest = $i.CreationTime }
        if ($i.Name -eq '.git') { $r.Repos += $d.FullName }
        if ($i -is [IO.DirectoryInfo]) { if (-not (Test-Link $i)) { $stack.Push($i) } } else { $r.Files++; $r.Bytes += $i.Length }
      }
    } catch { $r.Error = $true }
  }
  $r
}

# True khi repo con thay doi, con stash, co commit chua push, hoac git khong tra loi duoc.
function Test-Unsaved($Repo) {
  if (-not (Get-Command git -ErrorAction SilentlyContinue)) { return $true }
  foreach ($q in @('status', '--porcelain'), @('stash', 'list'), @('log', 'HEAD', '--branches', '--not', '--remotes', '--oneline', '-1')) {
    $out = & git -c core.fsmonitor=false -C $Repo @q 2>$null
    if ($LASTEXITCODE -ne 0 -or $out) { return $true }
  }
  $false
}

$seen = @{}; $rows = @()
foreach ($r in $Root) {
  $full = [IO.Path]::GetFullPath($r).TrimEnd('\')
  if ($seen[$full.ToLower()]) { continue }; $seen[$full.ToLower()] = $true
  $dir = Get-Item -LiteralPath $full -Force -ErrorAction SilentlyContinue
  if (-not $dir -or $dir -isnot [IO.DirectoryInfo] -or (Test-Link $dir) -or $dir.Name -notmatch '(^|[-_. ])te?mp$' -or (Test-Path -LiteralPath "$full\.git")) {
    Write-Output "BO QUA $full : khong phai thu muc tam (ten phai la temp hoac tmp)"; continue
  }
  # Thu muc claude\<nhom>\<phien>: xet tung phien, khong xet ca cum.
  $items = foreach ($i in $dir.GetFileSystemInfos()) {
    if ($i.Name -eq 'claude' -and $i -is [IO.DirectoryInfo] -and -not (Test-Link $i)) {
      foreach ($g in $i.GetDirectories()) { if (-not (Test-Link $g)) { $g.GetDirectories() } }
    } else { $i }
  }
  foreach ($i in $items) {
    if ($Only -and -not ($Only | Where-Object { $i.Name -like $_ })) { continue }
    $m = Measure-Item $i; $left = $i.Name -match '^del-[0-9a-f]{32}\.deleting$'
    $why = if (Test-Link $i) { 'lien ket' }
      elseif ($left) { '' }
      elseif ($m.Error) { 'khong doc het duoc' }
      elseif ($m.Newest -gt $cut) { "moi hon $Days ngay" }
      elseif (Test-Running $i) { 'dang chay' }
      elseif (-not $IncludeRepos -and ($m.Repos | Where-Object { Test-Unsaved $_ })) { 'repo chua luu' }
      else { '' }
    $rows += [pscustomobject]@{ Root = $full; Item = $i; Files = $m.Files; Bytes = $m.Bytes; Keep = $why
      Group = ($i.Name -replace '[-_.][A-Za-z0-9]{6}$', '-#' -replace '\d+.*$', '#') }
  }
}
function Show($Title, $Set) {
  $f = ($Set | Measure-Object Files -Sum).Sum; $b = ($Set | Measure-Object Bytes -Sum).Sum
  Write-Output ("{0}: {1} muc, {2:N0} file, {3:N0} MB" -f $Title, @($Set).Count, [long]$f, ($b / 1MB))
}
$go = @($rows | Where-Object { -not $_.Keep }); $stay = @($rows | Where-Object { $_.Keep })
foreach ($g in $rows | Group-Object Root) { Show "TONG $($g.Name)" $g.Group }
Show 'XOA DUOC' $go
$go | Group-Object Root, Group | ForEach-Object { [pscustomobject]@{ Files = ($_.Group | Measure-Object Files -Sum).Sum; MB = [math]::Round(($_.Group | Measure-Object Bytes -Sum).Sum / 1MB, 1); Muc = $_.Count; Nhom = $_.Group[0].Group; O = $_.Group[0].Root } } |
  Sort-Object Files -Descending | Select-Object -First 20 | Format-Table -AutoSize | Out-String -Width 200
foreach ($g in $stay | Group-Object Keep) { Show "GIU ($($g.Name))" $g.Group }
$stay | Where-Object { $_.Keep -in 'repo chua luu', 'khong doc het duoc' } | ForEach-Object { "  $($_.Keep): $($_.Item.FullName)" }
if (-not $Delete) { Write-Output 'CHUA XOA GI. Dua bang nay cho nguoi dung; duoc dong y thi chay lai voi -Delete.'; exit 0 }

$ok = 0; $busy = 0; $files = 0
foreach ($r in $go) {
  $path = $r.Item.FullName
  if ($r.Item -is [IO.DirectoryInfo]) {
    # Doi ten truoc: thu muc dang mo se doi ten that bai va duoc giu nguyen ven.
    $gone = $path
    if ($r.Item.Name -notmatch '^del-[0-9a-f]{32}\.deleting$') { $gone = Join-Path (Split-Path $path) "del-$([guid]::NewGuid().ToString('N')).deleting"; try { [IO.Directory]::Move($path, $gone) } catch { $busy++; continue } }
    & cmd.exe /d /c rd /s /q "\\?\$gone" 2>$null | Out-Null   # rd go lien ket, khong xoa dau kia
    if (Test-Path -LiteralPath $gone) { $busy++; continue }
  } else { try { [IO.File]::Delete($path) } catch { $busy++; continue } }
  $ok++; $files += $r.Files
}
Write-Output ("DA XOA {0} muc, {1:N0} file. Con bi giu: {2} muc (lan sau don tiep)." -f $ok, $files, $busy)
```

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File clean-temp.ps1            # chỉ đếm
powershell -NoProfile -ExecutionPolicy Bypass -File clean-temp.ps1 -Delete    # sau khi được đồng ý
```

- Đồ thử vừa làm hôm nay, chính phiên này tạo ra: `-Days 0 -Only 'ten-du-an-thu-*' -Delete`.
- Temp có hàng trăm nghìn file thì lần đếm đầu mất vài phút: chạy nền, đừng chạy hai bản cùng lúc.
- `repo chua luu`: mở từng repo xem. Chỉ dùng `-IncludeRepos` khi người dùng đã đồng ý bỏ chúng, kèm `-Only` đúng tên.

## 3. macOS, Linux

Hệ thống tự dọn phần lớn. Xem trước mục cũ hơn 7 ngày của chính mình: `find "${TMPDIR:-/tmp}/" -mindepth 1 -maxdepth 1 -user "$(id -un)" -mtime +7`. Đưa danh sách cho người dùng, kiểm repo như trên rồi xóa từng tên; không ghép thẳng `-exec rm -rf`, vì `-mtime` chỉ xét thư mục ngoài cùng, bên trong có thể vẫn đang dùng.

## 4. Để không đầy lại

1. **Dọn khi xong việc.** Phiên tạo gì thì phiên đó xóa. Script mở trình duyệt phải đóng trong `finally`; bị ngắt giữa chừng thì hồ sơ `puppeteer_dev_chrome_profile-*` còn nằm lại. Test tự xóa thư mục tạm cả khi thất bại.
2. **Chỗ tạm riêng cho Claude Code** (hỏi trước, vì sửa cấu hình của người dùng): trong `settings.json` của người dùng, đặt `"env": { "CLAUDE_CODE_TMPDIR": "<ổ đĩa>:/CLAUDE-TEMP" }`. Lệnh con cũng rải đồ ngay cạnh thư mục `claude` ở đó, nên phải dọn cả thư mục, không chỉ `claude`.
3. **Lịch hằng tuần** (hỏi trước): đặt script ở nơi cố định người dùng chọn, chạy tay một lần cho đúng, rồi:

```powershell
$script = '<đường dẫn đầy đủ>\clean-temp.ps1'
$do = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$script`" -Days 7 -Delete"
$when = New-ScheduledTaskTrigger -Weekly -DaysOfWeek Sunday -At 12pm
$set = New-ScheduledTaskSettingsSet -StartWhenAvailable -ExecutionTimeLimit (New-TimeSpan -Hours 1)
Register-ScheduledTask -TaskName 'Clean-Temp-Weekly' -Action $do -Trigger $when -Settings $set
```

Không đặt lịch lúc đăng nhập: chính nó sẽ làm mở máy chậm. Gỡ: `Unregister-ScheduledTask -TaskName 'Clean-Temp-Weekly'`. Máy đã có tác vụ dọn thì xem nó dọn những đâu trước, đừng thêm cái thứ hai.

## 5. Báo cáo

- Nêu số file và dung lượng trước, sau, và những gì được giữ kèm lý do.
- Không hứa "mở máy nhanh hơn X giây" khi chưa đo. Nhờ người dùng khởi động lại và bấm giờ từ lúc nhập mật khẩu tới lúc dùng được.
- Dọn rồi mà vẫn chậm thì nguyên nhân ở chỗ khác: xem Task Manager > Startup apps, dung lượng trống của ổ hệ thống, Windows Update đang chạy. Chỉ liệt kê, để người dùng quyết định tắt gì.
