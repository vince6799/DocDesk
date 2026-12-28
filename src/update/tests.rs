use super::*;

const URL: &str = "https://github.com/vince6799/DocGrove/releases/tag/v0.2.0";

fn cache(version: &str, url: &str, checked_at: Option<u64>) -> CheckCache {
    CheckCache {
        checked_at,
        latest_version: Some(version.into()),
        release_url: Some(url.into()),
    }
}

fn temp_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("docdesk-update-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("update-cache.json")
}

/// 本地 HTTP 服务器：对每个连接返回给定状态码与 Location，并把收到的请求行发回通道。
/// 返回值是带 /releases/latest 路径的检查端点地址，与生产环境形状一致。
#[allow(clippy::type_complexity)]
fn spawn_endpoint(
    responses: Vec<(u16, Option<String>)>,
) -> (String, std::sync::mpsc::Receiver<String>) {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/releases/latest", listener.local_addr().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for (status, location) in responses {
            let (stream, _) = match listener.accept() {
                Ok(accepted) => accepted,
                Err(_) => break,
            };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).unwrap();
                if header == "\r\n" || header.is_empty() {
                    break;
                }
            }
            tx.send(request_line).unwrap();
            let location_line = location
                .map(|value| format!("Location: {value}\r\n"))
                .unwrap_or_default();
            let mut stream = stream;
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 {status} X\r\n{location_line}Content-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                    .as_bytes(),
                )
                .unwrap();
        }
    });
    (base, rx)
}

fn tag_url(tag: &str) -> String {
    format!("https://github.com/vince6799/DocGrove/releases/tag/{tag}")
}

fn recv(rx: &std::sync::mpsc::Receiver<String>) -> String {
    rx.recv_timeout(Duration::from_secs(5)).unwrap()
}

fn assert_no_request(rx: &std::sync::mpsc::Receiver<String>) {
    assert!(
        rx.recv_timeout(Duration::from_millis(300)).is_err(),
        "不应发起网络请求"
    );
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
        "https://github.com/vince6799/DocGrove/releases/latest",
        "https://github.com/vince6799/DocDesk/releases/tag/v0.2.0",
        "not a url",
    ] {
        assert!(validate_release_url(bad).is_err(), "应拒绝 {bad}");
    }
}

#[test]
fn location_header_resolves_absolute_and_relative() {
    let base = "https://github.com/vince6799/DocGrove/releases/latest";
    let info = latest_from_location(base, URL).unwrap();
    assert_eq!(info.version, "0.2.0");
    assert_eq!(info.url, URL);

    let relative = "/vince6799/DocGrove/releases/tag/v0.2.1";
    let info = latest_from_location(base, relative).unwrap();
    assert_eq!(info.version, "0.2.1");
    assert_eq!(
        info.url,
        "https://github.com/vince6799/DocGrove/releases/tag/v0.2.1"
    );
}

#[test]
fn location_header_rejects_foreign_or_missing_tags() {
    let base = "https://github.com/vince6799/DocGrove/releases/latest";
    assert!(latest_from_location(base, "").is_err());
    assert!(
        latest_from_location(
            base,
            "https://github.com/vince6799/DocGrove/releases/latest"
        )
        .is_err()
    );
    assert!(latest_from_location(base, "https://example.com/DocDesk/releases/tag/v0.2.0").is_err());
    assert!(
        latest_from_location(base, "https://github.com/someone/else/releases/tag/v0.2.0").is_err()
    );
    assert!(
        latest_from_location(
            base,
            "https://github.com/vince6799/DocDesk/compare/v0.1.16...v0.1.17"
        )
        .is_err()
    );
}

// BHV-update-check-001
#[test]
fn bhv_update_check_001_startup_check_resolves_via_redirect() {
    // Given 无 24 小时内缓存；When 启动检查执行；Then 请求发往新仓库的 /releases/latest，结果从 Location 解析
    assert!(
        RELEASE_LATEST.ends_with("github.com/vince6799/DocGrove/releases/latest"),
        "生产端点应指向新仓库: {RELEASE_LATEST}"
    );
    let (base, rx) = spawn_endpoint(vec![(302, Some(tag_url("v0.2.0")))]);
    let path = temp_file("bhv001");
    let outcome = check_for_update_from(&base, "0.1.8", &path, false).unwrap();
    match outcome {
        CheckOutcome::Available(info) => {
            assert_eq!(info.version, "0.2.0");
            assert_eq!(info.url, URL);
        }
        other => panic!("期望检测到新版本，实际为 {other:?}"),
    }
    assert!(recv(&rx).starts_with("GET /releases/latest "));
}

// BHV-update-check-002
#[test]
fn bhv_update_check_002_cached_result_reused_within_24h() {
    // Given 缓存检查时间不足 24 小时；When 非强制检查触发；Then 不发网络请求，返回缓存结果
    let (base, rx) = spawn_endpoint(vec![]);
    let path = temp_file("bhv002");
    save_cache(&path, &cache("0.2.0", URL, Some(unix_time())));
    match check_for_update_from(&base, "0.1.8", &path, false).unwrap() {
        CheckOutcome::Available(info) => assert_eq!(info.version, "0.2.0"),
        other => panic!("期望使用缓存的新版本，实际为 {other:?}"),
    }
    assert_no_request(&rx);
}

// BHV-update-check-003
#[test]
fn bhv_update_check_003_forced_check_bypasses_throttle() {
    // Given 用户触发强制检查；When 检查执行；Then 即使有新鲜缓存也重新请求并刷新缓存
    let (base, rx) = spawn_endpoint(vec![(302, Some(tag_url("v0.2.1")))]);
    let path = temp_file("bhv003");
    save_cache(&path, &cache("0.1.8", URL, Some(unix_time())));
    match check_for_update_from(&base, "0.1.8", &path, true).unwrap() {
        CheckOutcome::Available(info) => assert_eq!(info.version, "0.2.1"),
        other => panic!("期望强制检查发现新版本，实际为 {other:?}"),
    }
    assert!(recv(&rx).starts_with("GET /releases/latest "));
    assert_eq!(read_cache(&path).latest_version.as_deref(), Some("0.2.1"));
}

// BHV-update-check-004
#[test]
fn bhv_update_check_004_newer_stable_version_is_available() {
    // Given 解析出的版本高于当前版本且非 pre-release；When 检查完成；Then 结果含版本号与本仓库发布页地址
    let (base, rx) = spawn_endpoint(vec![(302, Some(tag_url("v0.2.0")))]);
    let path = temp_file("bhv004");
    match check_for_update_from(&base, "0.1.17", &path, false).unwrap() {
        CheckOutcome::Available(info) => {
            assert_eq!(info.version, "0.2.0");
            assert_eq!(info.url, URL);
        }
        other => panic!("期望检测到新版本，实际为 {other:?}"),
    }
    recv(&rx);
}

// BHV-update-check-005
#[test]
fn bhv_update_check_005_same_or_older_version_is_up_to_date() {
    // Given 解析出的版本不高于当前版本；When 检查完成；Then 结果为"已是最新"
    for tag in ["v0.1.8", "v0.1.7"] {
        let (base, rx) = spawn_endpoint(vec![(302, Some(tag_url(tag)))]);
        let path = temp_file("bhv005");
        assert!(matches!(
            check_for_update_from(&base, "0.1.8", &path, false).unwrap(),
            CheckOutcome::UpToDate
        ));
        recv(&rx);
    }
}

// BHV-update-check-006
#[test]
fn bhv_update_check_006_pre_release_tag_is_ignored() {
    // Given 解析出的 tag 带预发布后缀；When 检查运行；Then 检查以错误结束，不提示更新
    let (base, rx) = spawn_endpoint(vec![(302, Some(tag_url("v1.0.0-rc.1")))]);
    let path = temp_file("bhv006");
    let error = check_for_update_from(&base, "0.1.8", &path, false).unwrap_err();
    assert!(error.to_string().contains("Ignoring pre-release"));
    recv(&rx);
}

// BHV-update-check-007
#[test]
fn bhv_update_check_007_foreign_release_page_is_rejected() {
    // Given 发布页地址不指向本仓库 releases/tag/；When 检查运行；Then 结果被拒绝并记录日志
    for location in [
        "https://example.com/DocDesk/releases/tag/v0.2.0",
        "https://github.com/someone/else/releases/tag/v0.2.0",
        "https://github.com/vince6799/DocGrove/releases/latest",
        "https://github.com/vince6799/DocDesk/releases/tag/v0.2.0",
    ] {
        let (base, rx) = spawn_endpoint(vec![(302, Some(location.into()))]);
        let path = temp_file("bhv007");
        let error = check_for_update_from(&base, "0.1.8", &path, false).unwrap_err();
        assert!(
            error.to_string().contains("DocGrove GitHub repository")
                || error.to_string().contains("release tag"),
            "应拒绝 {location}，实际 {error:#}"
        );
        recv(&rx);
    }
}

// BHV-update-check-008
#[test]
fn bhv_update_check_008_failure_is_reported_without_update() {
    // Given 端点返回非 302 或 Location 缺失；When 检查失败；Then 记录日志并返回错误，不提示更新
    let (base, rx) = spawn_endpoint(vec![(200, None)]);
    let path = temp_file("bhv008");
    let error = check_for_update_from(&base, "0.1.8", &path, false).unwrap_err();
    assert!(error.to_string().contains("instead of a redirect"));
    recv(&rx);

    let (base, rx) = spawn_endpoint(vec![(500, None)]);
    let error = check_for_update_from(&base, "0.1.8", &path, false).unwrap_err();
    assert!(error.to_string().contains("HTTP 500"));
    recv(&rx);

    let (base, rx) = spawn_endpoint(vec![(302, None)]);
    let error = check_for_update_from(&base, "0.1.8", &path, false).unwrap_err();
    assert!(error.to_string().contains("Location"));
    recv(&rx);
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
