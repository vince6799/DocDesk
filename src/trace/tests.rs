//! 对应 spec `logging`（docs/specs/logging/spec.md）的行为测试。
//! 每个测试的注释引用其行为 ID（BHV-logging-NNN）。

use std::sync::{Arc, Mutex};
use std::thread;

use tracing_subscriber::Registry;
use tracing_subscriber::layer::SubscriberExt;

use super::*;
use crate::{LogLevel, log_debug, log_info};

/// 在一个隔离的订阅者下执行 `f`，返回输出的每一行日志。
fn capture(f: impl FnOnce()) -> Vec<String> {
    let lines: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = lines.clone();
    let subscriber = Registry::default().with(FlowLayer::new(move |line: &str| {
        sink.lock().unwrap().push(line.to_string());
    }));
    tracing::subscriber::with_default(subscriber, f);
    let out = lines.lock().unwrap().clone();
    out
}

/// 取出日志行中 `[日期时间,LEVEL,trace_id]` 的 trace_id 字段。
fn trace_id_of(line: &str) -> &str {
    let end = line
        .find(']')
        .unwrap_or_else(|| panic!("no closing bracket in: {line}"));
    let fields: Vec<&str> = line[1..end].split(',').collect();
    assert_eq!(fields.len(), 3, "expected [time,LEVEL,trace_id] in: {line}");
    fields[2]
}

fn is_uuid(text: &str) -> bool {
    uuid::Uuid::parse_str(text).is_ok()
}

// BHV-logging-001: 流程内的日志行带有该流程的 trace id
#[test]
fn bhv_logging_001_line_inside_flow_carries_its_trace_id() {
    let lines = capture(|| {
        let _flow = flow("test");
        emit(LogLevel::Info, "src/lib.rs", 42, "hello");
    });
    assert_eq!(lines.len(), 1, "expected one line, got {lines:?}");
    let line = &lines[0];
    assert!(is_uuid(trace_id_of(line)), "trace id is not a UUID: {line}");
    assert!(
        line.ends_with("] lib.rs:42 hello"),
        "unexpected layout: {line}"
    );
    assert!(line.contains(",INFO,"), "missing level: {line}");
}

// BHV-logging-002: 流程外的日志行显示占位符
#[test]
fn bhv_logging_002_line_outside_flow_shows_dash() {
    let lines = capture(|| {
        emit(LogLevel::Info, "src/lib.rs", 1, "no flow");
    });
    assert_eq!(lines.len(), 1, "expected one line, got {lines:?}");
    assert_eq!(trace_id_of(&lines[0]), "-", "{}", lines[0]);
}

// BHV-logging-003: 连续的两个流程使用不同的 trace id
#[test]
fn bhv_logging_003_consecutive_flows_get_distinct_ids() {
    let lines = capture(|| {
        {
            let _a = flow("first");
            emit(LogLevel::Info, "src/lib.rs", 1, "a");
        }
        {
            let _b = flow("second");
            emit(LogLevel::Info, "src/lib.rs", 2, "b");
        }
    });
    assert_eq!(lines.len(), 2, "expected two lines, got {lines:?}");
    let (a, b) = (trace_id_of(&lines[0]), trace_id_of(&lines[1]));
    assert!(is_uuid(a) && is_uuid(b), "not UUIDs: {a} {b}");
    assert_ne!(a, b, "two flows shared an id");
}

// BHV-logging-004: 派生线程中的日志使用父流程的 trace id
#[test]
fn bhv_logging_004_spawned_thread_inherits_parent_flow_id() {
    let lines = capture(|| {
        let _flow = flow("save");
        emit(LogLevel::Info, "src/lib.rs", 1, "parent");
        spawn_in_flow(|| {
            emit(LogLevel::Info, "src/lib.rs", 2, "child");
        })
        .join()
        .unwrap();
    });
    assert_eq!(lines.len(), 2, "expected two lines, got {lines:?}");
    let parent = trace_id_of(&lines[0]);
    let child = trace_id_of(&lines[1]);
    assert!(is_uuid(parent), "parent id is not a UUID: {parent}");
    assert_eq!(child, parent, "child thread did not inherit the flow id");
}

// BHV-logging-005: 文件变化触发的扫描使用新的 trace id
#[test]
fn bhv_logging_005_scan_after_file_change_starts_new_flow() {
    let lines = capture(|| {
        // 监听线程：不属于任何流程，日志显示 `-`
        let watcher_dispatch = tracing::Dispatch::default();
        let watcher = thread::spawn(move || {
            tracing::dispatcher::with_default(&watcher_dispatch, || {
                emit(LogLevel::Info, "src/bin/docdesk-ui.rs", 1, "watcher");
            });
        });
        watcher.join().unwrap();

        // 扫描线程：与生产代码相同，通过 spawn_flow 开始一个新的流程
        let scan = spawn_flow("scan", || {
            emit(LogLevel::Info, "src/scan.rs", 1, "scan");
        });
        scan.join().unwrap();
    });
    assert_eq!(lines.len(), 2, "expected two lines, got {lines:?}");
    assert_eq!(trace_id_of(&lines[0]), "-", "{}", lines[0]);
    let scan_id = trace_id_of(&lines[1]);
    assert!(is_uuid(scan_id), "scan id is not a UUID: {scan_id}");
}

// BHV-logging-006: 扫描线程中的 panic 带有该流程的 trace id
#[test]
fn bhv_logging_006_panic_inside_flow_carries_flow_id() {
    crate::install_panic_log();
    let lines = capture(|| {
        let _flow = flow("scan");
        emit(LogLevel::Info, "src/scan.rs", 1, "before");
        let result = std::panic::catch_unwind(|| {
            panic!("boom");
        });
        assert!(result.is_err());
    });
    let before = lines
        .iter()
        .find(|l| l.contains(" before"))
        .unwrap_or_else(|| panic!("missing marker line in {lines:?}"));
    let panic_line = lines
        .iter()
        .find(|l| l.contains("Panic occurred"))
        .unwrap_or_else(|| panic!("missing panic line in {lines:?}"));
    assert_eq!(
        trace_id_of(panic_line),
        trace_id_of(before),
        "panic line does not carry the flow id: {panic_line}"
    );
}

// BHV-logging-006: 派生的扫描线程中 panic 的日志带有该流程的 trace id（真实线程，经 spawn_in_flow）
#[test]
fn bhv_logging_006_panic_in_spawned_thread_carries_flow_id() {
    crate::install_panic_log();
    let lines = capture(|| {
        let _flow = flow("scan");
        emit(LogLevel::Info, "src/scan.rs", 1, "before-thread-panic");
        spawn_in_flow(|| {
            let result = std::panic::catch_unwind(|| {
                panic!("thread-boom");
            });
            assert!(result.is_err());
        })
        .join()
        .unwrap();
    });
    let before = lines
        .iter()
        .find(|l| l.contains("before-thread-panic"))
        .unwrap_or_else(|| panic!("missing marker line in {lines:?}"));
    let panic_line = lines
        .iter()
        .find(|l| l.contains("Panic occurred") && l.contains("thread-boom"))
        .unwrap_or_else(|| panic!("missing panic line in {lines:?}"));
    assert_eq!(
        trace_id_of(panic_line),
        trace_id_of(before),
        "panic line in the spawned thread does not carry the flow id: {panic_line}"
    );
}

// BHV-logging-007: 低于设定级别的日志不输出
#[test]
fn bhv_logging_007_lines_below_configured_level_are_not_emitted() {
    let _level_guard = crate::LOG_LEVEL_TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::set_log_level(LogLevel::Info);
    let lines = capture(|| {
        log_debug!("hidden");
        log_info!("shown");
    });
    crate::set_log_level(LogLevel::Info);
    assert_eq!(lines.len(), 1, "expected only the INFO line, got {lines:?}");
    assert!(lines[0].contains("shown"), "{}", lines[0]);
    assert!(!lines.iter().any(|l| l.contains("hidden")), "{lines:?}");
}

// BHV-logging-005（运行时）：后台扫描在自己的新流程中运行，不沿用调用者（UI 事件）的 trace id。
// 调用的是 scan::spawn_fingerprint_scan，即 UI 实际使用的同一个函数。
#[test]
fn bhv_logging_005_fingerprint_scan_runs_in_its_own_flow() {
    let baseline = Arc::new(Mutex::new(crate::scan::FingerprintBaseline {
        generation: 1,
        scanning: true,
        ..Default::default()
    }));
    let lines = capture(|| {
        let _ui_event = flow("ui-event");
        emit(
            LogLevel::Info,
            "src/bin/docdesk-ui.rs",
            1,
            "requested-by-ui",
        );
        let handle = crate::scan::spawn_fingerprint_scan(
            |_report: &mut dyn FnMut(u64)| Ok(Some(42)),
            1,
            baseline.clone(),
            || {},
            std::time::Instant::now(),
            false,
        );
        handle.join().unwrap();
    });
    let parent = lines
        .iter()
        .find(|l| l.contains("requested-by-ui"))
        .unwrap_or_else(|| panic!("missing parent line in {lines:?}"));
    let scan = lines
        .iter()
        .find(|l| l.contains("Background fingerprint scan started"))
        .unwrap_or_else(|| panic!("missing scan line in {lines:?}"));
    let scan_id = trace_id_of(scan);
    assert!(is_uuid(scan_id), "scan id is not a UUID: {scan}");
    assert_ne!(
        scan_id,
        trace_id_of(parent),
        "background scan reused the UI event's trace id"
    );
    assert_eq!(baseline.lock().unwrap().value, Some(42));
}

/// 二进制入口（UI）的源码，用于接线检查（忽略注释行）。
const UI_SOURCE: &str = include_str!("../bin/docdesk-ui.rs");

fn ui_code_contains(needle: &str) -> bool {
    UI_SOURCE
        .lines()
        .any(|line| !line.trim_start().starts_with("//") && line.contains(needle))
}

// BHV-logging-005（接线）：配置变更处理开始自己的流程（spec 流程入口「配置变更」）。
// 这是源码文本检查：只接受非注释行。运行时检查需要把监听循环提取到库中（未做）。
#[test]
fn bhv_logging_005_ui_config_change_starts_its_own_flow() {
    assert!(
        ui_code_contains("flow(docdesk::trace::FLOW_CONFIG_CHANGE)"),
        "config change handling does not start a flow"
    );
}
