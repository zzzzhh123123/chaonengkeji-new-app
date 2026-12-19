use reqwest::blocking::Client;
use sha2::{Digest, Sha256};
use std::{
    fs,
    process::{Command, Stdio},
    time::Duration,
};

const REPOSITORY: &str = "zzzzhh123123/chaonengkeji-updates";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct AvailableUpdate {
    pub version: String,
    pub notes: String,
    exe_url: String,
    sha256_url: String,
}

fn client() -> Result<Client, String> {
    Client::builder()
        .user_agent(concat!("Chaonengkeji/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("无法初始化更新网络连接：{e}"))
}

pub fn check_latest() -> Result<Option<AvailableUpdate>, String> {
    let http = client()?;
    // Test builds only inspect explicitly marked prereleases. Stable builds continue
    // to use GitHub's latest-release endpoint and can never see the test channel.
    let release = if option_env!("CHAONENGKEJI_UPDATE_CHANNEL") == Some("test") {
        let response = http
            .get(format!(
                "https://api.github.com/repos/{REPOSITORY}/releases?per_page=30"
            ))
            .send()
            .map_err(|e| format!("检查测试更新失败：{e}"))?
            .error_for_status()
            .map_err(|e| format!("读取测试 Release 失败：{e}"))?;
        let releases: Vec<serde_json::Value> = response
            .json()
            .map_err(|e| format!("解析测试版本信息失败：{e}"))?;
        releases.into_iter().find(|item| {
            item.get("prerelease").and_then(|v| v.as_bool()) == Some(true)
                && item
                    .get("tag_name")
                    .and_then(|v| v.as_str())
                    .is_some_and(|tag| tag.starts_with("test-v"))
        })
    } else {
        let response = http
            .get(format!(
                "https://api.github.com/repos/{REPOSITORY}/releases/latest"
            ))
            .send()
            .map_err(|e| format!("检查更新失败：{e}"))?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let response = response
            .error_for_status()
            .map_err(|e| format!("读取 GitHub Release 失败：{e}"))?;
        Some(
            response
                .json()
                .map_err(|e| format!("解析版本信息失败：{e}"))?,
        )
    };
    let Some(release) = release else {
        return Ok(None);
    };
    let tag = release
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let version = release_version(
        tag,
        option_env!("CHAONENGKEJI_UPDATE_CHANNEL") == Some("test"),
    )
    .unwrap_or("");
    if !valid_version(version) {
        return Err("GitHub Release 的版本号格式无效。".into());
    }
    if compare_versions(version, CURRENT_VERSION) <= 0 {
        return Ok(None);
    }
    let assets = release
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or("Release 缺少文件列表。")?;
    let asset_url = |name: &str| {
        assets
            .iter()
            .find(|asset| asset.get("name").and_then(|v| v.as_str()) == Some(name))
            .and_then(|asset| asset.get("browser_download_url"))
            .and_then(|v| v.as_str())
            .map(str::to_owned)
    };
    let exe_url = asset_url("chaonengkeji.exe").ok_or("Release 缺少 chaonengkeji.exe。")?;
    let sha256_url = asset_url("sha256.txt").ok_or("Release 缺少 sha256.txt 校验文件。")?;
    let notes = release
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("此版本未提供更新说明。")
        .to_string();
    Ok(Some(AvailableUpdate {
        version: version.to_string(),
        notes,
        exe_url,
        sha256_url,
    }))
}

fn release_version(tag: &str, test_channel: bool) -> Option<&str> {
    if test_channel {
        tag.strip_prefix("test-v")
    } else {
        tag.strip_prefix('v')
    }
}

fn parse_sha256(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let hash = fields.next()?;
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            Some(hash.to_ascii_lowercase())
        } else {
            None
        }
    })
}

fn valid_version(value: &str) -> bool {
    let core = value.split('-').next().unwrap_or("");
    let parts: Vec<_> = core.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

fn compare_versions(left: &str, right: &str) -> i8 {
    let parse = |v: &str| -> Vec<u64> {
        v.split('.')
            .take(3)
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    let a = parse(left);
    let b = parse(right);
    for i in 0..3 {
        match a[i].cmp(&b[i]) {
            std::cmp::Ordering::Greater => return 1,
            std::cmp::Ordering::Less => return -1,
            std::cmp::Ordering::Equal => {}
        }
    }
    0
}

pub fn download_and_launch(update: &AvailableUpdate) -> Result<(), String> {
    let http = client()?;
    let sha_text = http
        .get(&update.sha256_url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("下载校验文件失败：{e}"))?
        .text()
        .map_err(|e| format!("读取校验文件失败：{e}"))?;
    let expected = parse_sha256(&sha_text)
        .ok_or("校验文件中没有有效的 SHA-256。")?;

    let bytes = http
        .get(&update.exe_url)
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("下载更新失败：{e}"))?
        .bytes()
        .map_err(|e| format!("读取更新文件失败：{e}"))?;
    if bytes.len() < 1024 * 1024 {
        return Err("下载文件大小异常，已取消更新。".into());
    }
    let actual = format!("{:x}", Sha256::digest(&bytes));
    if actual != expected {
        return Err("SHA-256 校验失败，旧版本未作任何更改。".into());
    }

    let target = std::env::current_exe().map_err(|e| format!("无法定位当前程序：{e}"))?;
    let temp_dir = std::env::temp_dir().join("ChaonengkejiUpdate");
    fs::create_dir_all(&temp_dir).map_err(|e| format!("无法创建临时更新目录：{e}"))?;
    let staged = temp_dir.join("chaonengkeji.new.exe");
    fs::write(&staged, &bytes).map_err(|e| format!("保存更新文件失败：{e}"))?;

    let script_path = temp_dir.join("install-update.ps1");
    let script = r#"
$ErrorActionPreference = 'Stop'
$log = Join-Path (Split-Path $args[1]) 'install-update.log'

function Write-Log([string]$message) {
    try {
        $line = "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $message"
        $encoding = [System.Text.UTF8Encoding]::new($true)
        [System.IO.File]::AppendAllText(
            $log,
            $line + [Environment]::NewLine,
            $encoding
        )
    }
    catch {
        # Logging is best-effort and must never interrupt installation or rollback.
    }
}

try {
    $parentPid = [int]$args[0]
    $staged = $args[1]
    $target = $args[2]
    $backup = "$target.previous"

    Write-Log "安装脚本启动。PID=$parentPid"
    Write-Log "Staged=$staged"
    Write-Log "Target=$target"

    if (-not (Test-Path -LiteralPath $staged)) {
        throw "更新文件不存在：$staged"
    }

    if (-not (Test-Path -LiteralPath $target)) {
        throw "目标程序不存在：$target"
    }

    Wait-Process -Id $parentPid -Timeout 60 -ErrorAction SilentlyContinue
    Write-Log "等待旧程序结束完成。"

    if (Get-Process -Id $parentPid -ErrorAction SilentlyContinue) {
        throw "旧程序仍在运行，无法替换。"
    }

    if (Test-Path -LiteralPath $backup) {
        throw "旧版本备份文件已存在，为保护备份，取消本次更新：$backup"
    }

    try {
        Move-Item -LiteralPath $target -Destination $backup -Force
        Write-Log "旧程序已备份。"

        Move-Item -LiteralPath $staged -Destination $target -Force
        Write-Log "新程序已替换。"

        $newProcess = Start-Process `
            -FilePath $target `
            -WorkingDirectory (Split-Path $target) `
            -PassThru

        Write-Log "新程序已启动。PID=$($newProcess.Id)"
        Start-Sleep -Seconds 10
        $newProcess.Refresh()

        if ($newProcess.HasExited) {
            throw "新版本启动后退出，正在恢复旧版本。"
        }

        Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
        Write-Log "更新成功。"
    }
    catch {
        Write-Log "替换或启动失败：$($_ | Out-String)"

        if (Test-Path -LiteralPath $backup) {
            if (Test-Path -LiteralPath $target) {
                Remove-Item -LiteralPath $target -Force -ErrorAction Stop
            }
            Move-Item -LiteralPath $backup -Destination $target -Force
            Write-Log "旧程序已恢复。"
        }

        throw
    }
}
catch {
    Write-Log "安装失败：$($_ | Out-String)"
    exit 1
}
"#;
    let mut script_bytes = vec![0xEF, 0xBB, 0xBF];
script_bytes.extend_from_slice(script.as_bytes());
fs::write(&script_path, script_bytes)
    .map_err(|e| format!("无法准备安装程序：{e}"))?;
    let pid = std::process::id().to_string();
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_path)
        .arg(pid)
        .arg(&staged)
        .arg(&target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("无法启动更新安装程序：{e}"))?;
    std::process::exit(0);
}

pub fn current_version() -> &'static str {
    CURRENT_VERSION
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_channel_accepts_only_v_tags() {
        assert_eq!(release_version("v0.2.3", false), Some("0.2.3"));
        assert_eq!(release_version("test-v0.2.3", false), None);
    }

    #[test]
    fn test_channel_accepts_only_test_v_tags() {
        assert_eq!(release_version("test-v0.2.3", true), Some("0.2.3"));
        assert_eq!(release_version("v0.2.3", true), None);
    }

    #[test]
    fn versions_are_validated_and_compared() {
        assert!(valid_version("0.2.3"));
        assert!(!valid_version("0.2"));
        assert!(!valid_version("0.x.3"));
        assert_eq!(compare_versions("0.2.3", "0.2.2"), 1);
        assert_eq!(compare_versions("0.2.2", "0.2.2"), 0);
        assert_eq!(compare_versions("0.2.1", "0.2.2"), -1);
    }

    #[test]
    fn sha256_parser_accepts_hash_and_rejects_invalid_text() {
        let hash = "A".repeat(64);
        assert_eq!(parse_sha256(&format!("{hash}  chaonengkeji.exe")), Some("a".repeat(64)));
        assert_eq!(parse_sha256("not-a-hash"), None);
        assert_eq!(parse_sha256(&"a".repeat(63)), None);
    }
}
