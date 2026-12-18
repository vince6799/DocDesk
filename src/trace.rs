//! 执行流程的 trace id（spec: logging，ADR-shared-00001 / ADR-shared-00002）。
//!
//! 每个执行流程开始时用 `flow` 创建一个带 `trace_id` 字段的 span；日志事件由 `FlowLayer` 读取
//! 所在 span 的 trace id，按 `[日期时间,LEVEL,trace_id] 文件名:行号 消息` 格式输出。

use std::fmt;
use std::path::Path;
use std::sync::Once;
use std::thread::JoinHandle;

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Registry;
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;

use crate::LogLevel;

/// 流程名（UI 与库共用，接线测试据此检查）。
pub const FLOW_SCAN: &str = "scan";
pub const FLOW_UPDATE_CHECK: &str = "update-check";
pub const FLOW_CONFIG_CHANGE: &str = "config-change";

/// 流程 span 上保存的 trace id。
struct TraceId(String);

/// 从 span 属性或事件中取出需要的字段。
#[derive(Default)]
struct FieldVisitor {
    trace_id: Option<String>,
    file: Option<String>,
    line: Option<u64>,
    message: Option<String>,
}

impl Visit for FieldVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "trace_id" => self.trace_id = Some(value.to_string()),
            "file" => self.file = Some(value.to_string()),
            _ => {}
        }
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        if field.name() == "line" {
            self.line = Some(value);
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.message = Some(format!("{value:?}"));
        }
    }
}

/// 把格式化后的日志行交给 `sink`（生产环境：标准错误与日志文件）。
pub struct FlowLayer {
    sink: Box<dyn Fn(&str) + Send + Sync>,
}

impl FlowLayer {
    pub fn new(sink: impl Fn(&str) + Send + Sync + 'static) -> Self {
        Self {
            sink: Box::new(sink),
        }
    }
}

impl<S> Layer<S> for FlowLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let mut visitor = FieldVisitor::default();
        attrs.record(&mut visitor);
        if let (Some(trace_id), Some(span)) = (visitor.trace_id, ctx.span(id)) {
            span.extensions_mut().insert(TraceId(trace_id));
        }
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        let mut visitor = FieldVisitor::default();
        event.record(&mut visitor);

        // 从最内层的 span 开始查找，取最近的流程 trace id
        let trace_id = ctx
            .event_scope(event)
            .and_then(|scope| {
                scope
                    .into_iter()
                    .find_map(|span| span.extensions().get::<TraceId>().map(|t| t.0.clone()))
            })
            .unwrap_or_else(|| "-".to_string());

        let level = match *event.metadata().level() {
            Level::ERROR => "ERROR",
            Level::WARN => "WARN",
            Level::INFO => "INFO",
            Level::DEBUG | Level::TRACE => "DEBUG",
        };
        let name = visitor
            .file
            .as_deref()
            .map(|f| {
                Path::new(f)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| f.to_string())
            })
            .unwrap_or_else(|| "?".to_string());
        let line = visitor
            .line
            .map(|l| l.to_string())
            .unwrap_or_else(|| "?".to_string());
        let text = format!(
            "[{},{},{}] {}:{} {}",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            level,
            trace_id,
            name,
            line,
            visitor.message.unwrap_or_default()
        );
        (self.sink)(&text);
    }
}

/// 安装生产环境的订阅者（标准错误与日志文件）。可多次调用，只生效一次。
pub fn init_tracing() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let subscriber =
            Registry::default().with(FlowLayer::new(|line: &str| crate::write_line(line)));
        let _ = tracing::subscriber::set_global_default(subscriber);
    });
}

/// 开始一个执行流程：生成新的 UUID 作为 trace id，返回进入状态的 span（离开作用域即结束流程）。
pub fn flow(name: &'static str) -> tracing::span::EnteredSpan {
    let id = uuid::Uuid::new_v4().to_string();
    tracing::info_span!("flow", name = name, trace_id = id.as_str()).entered()
}

/// 在新线程中执行 `f`，线程内的日志沿用当前流程的 trace id（并使用同一个订阅者）。
pub fn spawn_in_flow<F, T>(f: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let span = tracing::Span::current();
    let dispatch = tracing::Dispatch::default();
    std::thread::spawn(move || {
        tracing::dispatcher::with_default(&dispatch, || {
            let _entered = span.entered();
            f()
        })
    })
}

/// 在新线程中开始一个新的执行流程（不沿用父流程的 trace id），线程内执行 `f`。
/// 用于后台任务（扫描、更新检查）：每次执行都是独立的流程。
pub fn spawn_flow<F, T>(name: &'static str, f: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let dispatch = tracing::Dispatch::default();
    std::thread::spawn(move || {
        tracing::dispatcher::with_default(&dispatch, || {
            let _flow = flow(name);
            f()
        })
    })
}

/// 输出一条日志事件（由 `log_at!` 宏调用）。
pub fn emit(level: LogLevel, file: &str, line: u32, message: &str) {
    match level {
        LogLevel::Error => tracing::error!(file = file, line = line, "{}", message),
        LogLevel::Warn => tracing::warn!(file = file, line = line, "{}", message),
        LogLevel::Info => tracing::info!(file = file, line = line, "{}", message),
        LogLevel::Debug => tracing::debug!(file = file, line = line, "{}", message),
    }
}

#[cfg(test)]
mod tests;
