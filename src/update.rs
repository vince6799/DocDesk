use crate::{log_debug, log_info, log_warn};
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use semver::Version;
use serde::{Deserialize, Serialize};
use url::Url;

const RELEASE_LATEST: &str = "https://github.com/vince6799/DocDesk/releases/latest";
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
    checked_at: Option<u64>,
    latest_version: Option<String>,
    release_url: Option<String>,
}

/// Check the latest stable GitHub release through the releases/latest redirect, which is
/// not subject to the GitHub REST API rate limit. The result is cached separately from
/// user settings; a forced check bypasses the 24-hour interval.
pub fn check_for_update(current: &str, cache_path: &Path, force: bool) -> Result<CheckOutcome> {
    let _guard = CHECK_LOCK
        .lock()
        .map_err(|_| anyhow::anyhow!("Update check lock is poisoned"))?;
    let mut cache = read_cache(cache_path);
    let now = unix_time();

    if !force
        && cache
            .checked_at
            .is_some_and(|at| now.saturating_sub(at) < CHECK_INTERVAL.as_secs())
    {
        let age = now.saturating_sub(cache.checked_at.unwrap_or(now));
        log_debug!("Update check: using cached result ({age}s ago)");
        return cached_outcome(current, &cache).map_or(Ok(CheckOutcome::UpToDate), Ok);
    }

    let agent = ureq::AgentBuilder::new()
        // 不跟随重定向：302 的 Location 就是最新发布页，且不经过 REST API 限流
        .redirects(0)
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(8))
        .timeout_write(Duration::from_secs(5))
        .build();

    log_info!("Update check: requesting {RELEASE_LATEST} (current {current}, force {force})");
    let response = match agent
        .get(RELEASE_LATEST)
        .set("User-Agent", &format!("DocDesk/{current}"))
        .call()
    {
        Ok(response) => response,
        Err(ureq::Error::Status(code, response)) => {
            let headers = remote_headers(&response);
            let body = response.into_string().unwrap_or_default();
            log_failure(
                "remote error status",
                &format!("HTTP {code}{headers}"),
                &body,
            );
            bail!("Failed to resolve latest GitHub release: HTTP {code}");
        }
        Err(error) => {
            log_failure("network request failed", &error.to_string(), "");
            return Err(error).context("Failed to resolve latest GitHub release");
        }
    };

    let status = response.status();
    let headers = remote_headers(&response);
    if !(300..400).contains(&status) {
        let body = response.into_string().unwrap_or_default();
        log_failure(
            "no redirect from releases/latest",
            &format!("HTTP {status}{headers}"),
            &body,
        );
        bail!("GitHub releases/latest returned HTTP {status} instead of a redirect");
    }
    let location = response.header("Location").unwrap_or_default();
    let release = match latest_from_location(RELEASE_LATEST, location) {
        Ok(release) => release,
        Err(error) => {
            log_failure(
                "redirect Location parse failed",
                &format!("{error}{headers}"),
                location,
            );
            return Err(error);
        }
    };
    let latest = match Version::parse(&release.version) {
        Ok(latest) => latest,
        Err(error) => {
            log_failure(
                "release tag is not a valid SemVer version",
                &release.version,
                location,
            );
            return Err(error).context("Release tag is not a valid SemVer version");
        }
    };
    let current =
        Version::parse(current).context("Current app version is not a valid SemVer version")?;
    if !latest.pre.is_empty() {
        bail!("Ignoring pre-release version {}", release.version);
    }

    cache.checked_at = Some(now);
    cache.latest_version = Some(latest.to_string());
    cache.release_url = Some(release.url.clone());
    save_cache(cache_path, &cache);

    log_info!(
        "Update check complete: current {current}, latest {latest}, {}",
        if latest > current {
            "update available"
        } else {
            "up to date"
        }
    );
    if latest > current {
        Ok(CheckOutcome::Available(release))
    } else {
        Ok(CheckOutcome::UpToDate)
    }
}

/// 从 releases/latest 重定向的 Location 解析最新版本号与发布页地址。
/// GitHub 返回的可能是绝对地址或相对路径，统一用 Url::join 解析后再校验归属。
fn latest_from_location(base: &str, location: &str) -> Result<ReleaseInfo> {
    if location.is_empty() {
        bail!("Redirect response has no Location header");
    }
    let base = Url::parse(base).context("Invalid releases/latest base URL")?;
    let url = base
        .join(location)
        .context("Invalid redirect Location header")?
        .to_string();
    validate_release_url(&url)?;
    let tag = url
        .rsplit_once("/releases/tag/")
        .map(|(_, tag)| tag.to_owned())
        .context("Redirect Location does not point to a release tag")?;
    let version = tag.strip_prefix('v').unwrap_or(&tag).to_owned();
    Ok(ReleaseInfo { version, url })
}

/// 响应正文在日志中的最大字符数，避免错误页面撑爆日志文件
const LOG_BODY_LIMIT: usize = 2000;

/// 检查更新失败时输出日志：失败阶段、详情，以及远端返回的正文（截断）
fn log_failure(stage: &str, detail: &str, body: &str) {
    let shown: String = body.chars().take(LOG_BODY_LIMIT).collect();
    let more = if body.chars().count() > LOG_BODY_LIMIT {
        "... (truncated)"
    } else {
        ""
    };
    let body_text = if body.is_empty() {
        "<empty>".to_string()
    } else {
        format!("{shown}{more}")
    };
    log_warn!("Update check failed ({stage}): {detail}\nRemote response body: {body_text}");
}

/// 远端返回中与限流、请求追踪相关的响应头（用于排查 403/429 等情况）
fn remote_headers(response: &ureq::Response) -> String {
    let parts: Vec<String> = [
        "retry-after",
        "x-ratelimit-remaining",
        "x-ratelimit-reset",
        "x-github-request-id",
        "content-type",
    ]
    .iter()
    .filter_map(|name| response.header(name).map(|v| format!("{name}={v}")))
    .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(", headers: {}", parts.join("; "))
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
    let url = Url::parse(value).context("Invalid release page URL")?;
    if url.scheme() != "https"
        || url.host_str() != Some("github.com")
        || !url.path().starts_with("/vince6799/DocDesk/releases/tag/")
    {
        bail!("Release page URL does not belong to the DocDesk GitHub repository");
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
            fs::create_dir_all(parent).with_context(|| {
                format!(
                    "Failed to create update cache directory: {}",
                    parent.display()
                )
            })?;
        }
        let text = serde_json::to_vec(cache).context("Failed to serialize update cache")?;
        fs::write(path, text)
            .with_context(|| format!("Failed to write update cache: {}", path.display()))?;
        Ok(())
    })();
    if let Err(error) = result {
        log_warn!("Failed to save update cache: {error:#}");
    }
}

fn unix_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://github.com/vince6799/DocDesk/releases/tag/v0.2.0";

    fn cache(version: &str, url: &str, checked_at: Option<u64>) -> CheckCache {
        CheckCache {
            checked_at,
            latest_version: Some(version.into()),
            release_url: Some(url.into()),
        }
    }

    fn temp_file(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("docdesk-update-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("update-cache.json")
    }

    #[test]
    fn newer_cached_version_is_available() {
        match cached_outcome("0.1.8", &cache("0.2.0", URL, None)) {
            Some(CheckOutcome::Available(info)) => {
                assert_eq!(info.version, "0.2.0");
                assert_eq!(info.url, URL);
            }
            other => panic!("期望有新版本，实际为 {other:?}"),
        }
    }

    #[test]
    fn same_or_older_cached_version_is_up_to_date() {
        assert!(matches!(
            cached_outcome("0.2.0", &cache("0.2.0", URL, None)),
            Some(CheckOutcome::UpToDate)
        ));
        assert!(matches!(
            cached_outcome("0.3.0", &cache("0.2.0", URL, None)),
            Some(CheckOutcome::UpToDate)
        ));
    }

    #[test]
    fn invalid_versions_are_ignored() {
        assert!(cached_outcome("not-a-version", &cache("0.2.0", URL, None)).is_none());
        assert!(cached_outcome("0.1.8", &cache("v0.2", URL, None)).is_none());
        assert!(cached_outcome("0.1.8", &CheckCache::default()).is_none());
    }

    #[test]
    fn release_url_must_point_to_this_repo() {
        assert!(validate_release_url(URL).is_ok());
        for bad in [
            "http://github.com/vince6799/DocDesk/releases/tag/v0.2.0",
            "https://example.com/vince6799/DocDesk/releases/tag/v0.2.0",
            "https://github.com/someone/else/releases/tag/v0.2.0",
            "https://github.com/vince6799/DocDesk/releases/latest",
            "not a url",
        ] {
            assert!(validate_release_url(bad).is_err(), "应拒绝 {bad}");
        }
    }

    #[test]
    fn location_header_resolves_absolute_and_relative() {
        let base = "https://github.com/vince6799/DocDesk/releases/latest";
        let info = latest_from_location(base, URL).unwrap();
        assert_eq!(info.version, "0.2.0");
        assert_eq!(info.url, URL);

        let relative = "/vince6799/DocDesk/releases/tag/v0.2.1";
        let info = latest_from_location(base, relative).unwrap();
        assert_eq!(info.version, "0.2.1");
        assert_eq!(
            info.url,
            "https://github.com/vince6799/DocDesk/releases/tag/v0.2.1"
        );
    }

    #[test]
    fn location_header_rejects_foreign_or_missing_tags() {
        let base = "https://github.com/vince6799/DocDesk/releases/latest";
        assert!(latest_from_location(base, "").is_err());
        assert!(
            latest_from_location(base, "https://github.com/vince6799/DocDesk/releases/latest")
                .is_err()
        );
        assert!(
            latest_from_location(base, "https://example.com/DocDesk/releases/tag/v0.2.0").is_err()
        );
        assert!(
            latest_from_location(base, "https://github.com/someone/else/releases/tag/v0.2.0")
                .is_err()
        );
        assert!(
            latest_from_location(
                base,
                "https://github.com/vince6799/DocDesk/compare/v0.1.16...v0.1.17"
            )
            .is_err()
        );
    }

    #[test]
    fn cached_outcome_rejects_foreign_release_url() {
        let bad = cache("0.2.0", "https://example.com/x", None);
        assert!(cached_outcome("0.1.8", &bad).is_none());
    }

    #[test]
    fn fresh_cache_is_used_without_network() {
        // checked_at 为当前时间：24 小时内不会访问 GitHub，直接使用缓存结果
        let path = temp_file("fresh");
        save_cache(&path, &cache("0.2.0", URL, Some(unix_time())));
        match check_for_update("0.1.8", &path, false).unwrap() {
            CheckOutcome::Available(info) => assert_eq!(info.version, "0.2.0"),
            other => panic!("期望使用缓存的新版本，实际为 {other:?}"),
        }
    }

    #[test]
    fn cache_round_trips_through_disk() {
        let path = temp_file("roundtrip");
        let saved = cache("0.2.0", URL, Some(123));
        save_cache(&path, &saved);
        let loaded = read_cache(&path);
        assert_eq!(loaded.latest_version.as_deref(), Some("0.2.0"));
        assert_eq!(loaded.release_url.as_deref(), Some(URL));
        assert_eq!(loaded.checked_at, Some(123));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_or_corrupt_cache_is_treated_as_empty() {
        let path = temp_file("corrupt");
        assert!(read_cache(&path).latest_version.is_none());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ not json").unwrap();
        assert!(read_cache(&path).latest_version.is_none());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
