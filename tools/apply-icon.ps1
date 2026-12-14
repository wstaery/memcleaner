# 给 release 产物写入 exe 图标（标题栏 / 任务栏图标由程序运行时设置）
# 用法：pwsh -File tools/apply-icon.ps1
# 依赖：先执行 cargo +nightly build --release，并保证网络可下载 rcedit

param(
    [string]$Exe = ""
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
if ([string]::IsNullOrWhiteSpace($Exe)) {
    $Exe = Join-Path $root 'target\release\memcleaner.exe'
}
$ico = Join-Path $root 'assets\icon.ico'
$rcedit = Join-Path $env:TEMP 'rcedit-x64.exe'

if (-not (Test-Path $Exe)) { throw "找不到 exe：$Exe（请先 cargo +nightly build --release）" }
if (-not (Test-Path $ico)) { throw "找不到图标：$ico" }

if (-not (Test-Path $rcedit)) {
    Write-Host '下载 rcedit ...'
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/electron/rcedit/releases/latest/download/rcedit-x64.exe' -OutFile $rcedit
}

& $rcedit $Exe --set-icon $ico
if ($LASTEXITCODE -ne 0) { throw "rcedit 失败：$LASTEXITCODE" }

Write-Host "图标已写入：$Exe"
