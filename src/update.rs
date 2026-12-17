use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use semver::Version;
use serde::{Deserialize, Serialize};
use url::Url;

const RELEASE_API: &str = "https://api.github.com/repos/vince6799/DocDesk/releases/latest";
pub const CACHE_FILE_NAME: &str = "update-state.json";
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

static CHECK_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub version: String,
    pub url: String,
}

#[derive(Clone, Debug)]
pub enum CheckOutcome {
    UpToDate,
    Available(ReleaseInfo),
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct CheckCache {
    etag: Option<String>,
    checked_at: Option<u64>,
    latest_version: Option<String>,
    release_url: Option<String>,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
}

/// Check the latest stable GitHub release. The result and ETag are cached separately
/// from user settings; a forced check bypasses the 24-hour interval but still uses ETag.
pub fn check_for_update(current: &str, cache_path: &Path, force: bool) -> Result<CheckOutcome> {
    let _guard = CHECK_LOCK
        .lock()
        .map_err(|_| anyhow::anyhow!("更新检查锁已损坏"))?;
    let mut cache = read_cache(cache_path);
    let now = unix_time();

    if !force
        && cache
            .checked_at
            .is_some_and(|at| now.saturating_sub(at) < CHECK_INTERVAL.as_secs())
    {
        return cached_outcome(current, &cache).map_or(Ok(CheckOutcome::UpToDate), Ok);
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(8))
        .timeout_write(Duration::from_secs(5))
        .build();
    let mut request = agent
        .get(RELEASE_API)
        .set("User-Agent", &format!("DocDesk/{current}"))
        .set("Accept", "application/vnd.github+json");
    if let Some(etag) = &cache.etag {
        request = request.set("If-None-Match", etag);
    }

    let response = match request.call() {
        Ok(response) => response,
        Err(ureq::Error::Status(304, response)) => {
            cache.etag = response.header("ETag").map(str::to_owned).or(cache.etag);
            cache.checked_at = Some(now);
            save_cache(cache_path, &cache);
            return Ok(cached_outcome(current, &cache).unwrap_or(CheckOutcome::UpToDate));
        }
        Err(error) => return Err(error).context("查询 GitHub 最新版本失败"),
    };

    if response.status() != 200 {
        bail!("GitHub Releases API 返回 HTTP {}", response.status());
    }
    let etag = response.header("ETag").map(str::to_owned);
    let body = response
        .into_string()
        .context("读取 GitHub Releases 响应失败")?;
    let release: GithubRelease =
        serde_json::from_str(&body).context("解析 GitHub Releases 响应失败")?;
    let version = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name);
    let latest = Version::parse(version).context("Release 标签不是有效的 SemVer 版本")?;
    let current = Version::parse(current).context("当前程序版本不是有效的 SemVer 版本")?;
    if !latest.pre.is_empty() {
        bail!("忽略预发布版本 {}", release.tag_name);
    }
    validate_release_url(&release.html_url)?;

    cache.etag = etag;
    cache.checked_at = Some(now);
    cache.latest_version = Some(latest.to_string());
    cache.release_url = Some(release.html_url.clone());
    save_cache(cache_path, &cache);

    if latest > current {
        Ok(CheckOutcome::Available(ReleaseInfo {
            version: latest.to_string(),
            url: release.html_url,
        }))
    } else {
        Ok(CheckOutcome::UpToDate)
    }
}

fn cached_outcome(current: &str, cache: &CheckCache) -> Option<CheckOutcome> {
    let version = cache.latest_version.as_deref()?;
    let latest = Version::parse(version).ok()?;
    let current = Version::parse(current).ok()?;
    if latest > current {
        let url = cache.release_url.as_deref()?;
        validate_release_url(url).ok()?;
        Some(CheckOutcome::Available(ReleaseInfo {
            version: latest.to_string(),
            url: url.to_owned(),
        }))
    } else {
        Some(CheckOutcome::UpToDate)
    }
}

fn validate_release_url(value: &str) -> Result<()> {
    let url = Url::parse(value).context("Release 页面 URL 无效")?;
    if url.scheme() != "https"
        || url.host_str() != Some("github.com")
        || !url.path().starts_with("/vince6799/DocDesk/releases/tag/")
    {
        bail!("Release 页面 URL 不属于 DocDesk GitHub 仓库");
    }
    Ok(())
}

fn read_cache(path: &Path) -> CheckCache {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_cache(path: &Path, cache: &CheckCache) {
    let result = (|| -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("创建更新缓存目录失败：{}", parent.display()))?;
        }
        let text = serde_json::to_vec(cache).context("序列化更新缓存失败")?;
        fs::write(path, text).with_context(|| format!("写入更新缓存失败：{}", path.display()))?;
        Ok(())
    })();
    if let Err(error) = result {
        crate::log(&format!("保存自动更新缓存失败: {error:#}"));
    }
}

fn unix_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
