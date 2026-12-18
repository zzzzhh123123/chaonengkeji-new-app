[CmdletBinding()]
param(
    [ValidateSet("test", "stable")]
    [string]$Channel = "test",
    [switch]$SkipTests
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$TargetDir = "G:\rust-cache\target"
$DistDir = Join-Path $RepoRoot "dist\local-$Channel"

function Invoke-Step {
    param([string]$Name, [scriptblock]$Command)
    Write-Host "\`n===== $Name =====" -ForegroundColor Cyan
    & $Command
    if ($LASTEXITCODE -ne 0) {
        throw "$Name 失败，退出代码：$LASTEXITCODE"
    }
}

Set-Location $RepoRoot
Write-Host "项目目录：$RepoRoot"
Write-Host "构建通道：$Channel"
Write-Host "Cargo 缓存：$TargetDir"

foreach ($tool in @("cargo", "rustc", "rustfmt", "cl")) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "找不到 $tool。请在 VS 2026 x64 Native Tools / Developer PowerShell 中运行本脚本，并确认 Rust stable 工具链已安装。"
    }
}

$env:CARGO_TARGET_DIR = $TargetDir
if ($Channel -eq "test") {
    $env:CHAONENGKEJI_UPDATE_CHANNEL = "test"
} else {
    Remove-Item Env:CHAONENGKEJI_UPDATE_CHANNEL -ErrorAction SilentlyContinue
}

$versionLine = Select-String -Path (Join-Path $RepoRoot "Cargo.toml") -Pattern '^\s*version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $versionLine -or $versionLine.Line -notmatch '"([^"]+)"') {
    throw "无法从 Cargo.toml 读取版本号。"
}
$Version = $Matches[1]

Invoke-Step "检查 Rust 格式" { cargo fmt --all -- --check }

if (-not $SkipTests) {
    Invoke-Step "运行单元测试" { cargo test --bin chaonengkeji }
}

Invoke-Step "编译 Windows x64 Release" { cargo build --release --bin chaonengkeji }

$Exe = Join-Path $TargetDir "release\chaonengkeji.exe"
if (-not (Test-Path $Exe)) {
    throw "编译完成但找不到 EXE：$Exe"
}

if (Test-Path $DistDir) {
    Remove-Item $DistDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
Copy-Item $Exe (Join-Path $DistDir "chaonengkeji.exe")

if ($Channel -eq "test") {
    @'
@echo off
set "APPDATA=%USERPROFILE%\AppData\Roaming\Chaonengkeji-Test"
if not exist "%APPDATA%" mkdir "%APPDATA%"
start "" "%~dp0chaonengkeji.exe"
'@ | Set-Content -Encoding ASCII (Join-Path $DistDir "运行测试版.bat")

    @"
超能科技 Windows 客户端 - 更新器测试版

版本：$Version

请通过“运行测试版.bat”启动测试版。
测试版设置和投稿草稿独立保存在：
%USERPROFILE%\AppData\Roaming\Chaonengkeji-Test

请勿直接双击 chaonengkeji.exe，否则会使用默认 APPDATA 目录。
请勿将测试版文件覆盖正式版。
"@ | Set-Content -Encoding UTF8 (Join-Path $DistDir "测试说明.txt")
} else {
    @"
超能科技 Windows 客户端

版本：$Version

运行：双击 chaonengkeji.exe

系统要求：Windows 10/11 x64、Microsoft Edge WebView2 Runtime。
设置和投稿草稿保存在当前 Windows 用户的 %APPDATA%\Chaonengkeji 目录。
"@ | Set-Content -Encoding UTF8 (Join-Path $DistDir "运行说明.txt")
}

$Hash = (Get-FileHash $Exe -Algorithm SHA256).Hash.ToLowerInvariant()
"$Hash  chaonengkeji.exe" | Set-Content -Encoding ASCII (Join-Path $DistDir "sha256.txt")

$ZipName = if ($Channel -eq "test") {
    "Chaonengkeji-Test-Windows-x64-v$Version.zip"
} else {
    "Chaonengkeji-Windows-x64-v$Version.zip"
}
$ZipPath = Join-Path (Split-Path -Parent $DistDir) $ZipName
if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
Compress-Archive -Path (Join-Path $DistDir "*") -DestinationPath $ZipPath -Force

Write-Host "\`n===== 构建完成 =====" -ForegroundColor Green
Write-Host "版本：$Version"
Write-Host "EXE：$Exe"
Write-Host "输出目录：$DistDir"
Write-Host "ZIP：$ZipPath"
Write-Host "SHA-256：$Hash"
