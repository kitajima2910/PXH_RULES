# Dừng khi pxh.exe còn cần thư viện Visual C++: Windows mới cài chưa có sẵn các file đó.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = "Stop"
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes((Resolve-Path $Exe)))
$need = [regex]::Matches($text, "(?i)(vcruntime|msvcp)\d+\w*\.dll|api-ms-win-crt[\w-]*\.dll") | ForEach-Object Value | Sort-Object -Unique
if ($need) { throw "$Exe can: $($need -join ', ')" }
& $Exe --version
if ($LASTEXITCODE -ne 0) { throw "$Exe khong chay duoc" }
