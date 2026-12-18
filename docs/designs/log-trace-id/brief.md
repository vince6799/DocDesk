# 日志加入 trace id 以串起执行流程 / Add trace ids to log lines

状态 / Status: explore 完成；用户已采纳简报建议（见待决定项表）；ADR 尚未起草 / explore complete; user adopted the proposals (see decisions table); ADRs not yet drafted
分支 / Branch: `feat/log-trace-id`（从 `main` 切出，未提交 / cut from `main`, not committed）

## 问题 / Problem

日志行目前只有时间、级别、文件名和行号，无法把同一次执行（一次扫描、一次保存、一次更新检查）的多行日志串起来。
Log lines carry time, level, file and line, but nothing ties together the lines of one execution (one scan, one save, one update check).

## 目标 / Goal

每行日志的格式为 / Each line must read:

```
[日期时间,LEVEL,trace_id] 文件名:行号 具体消息
```

示例 / Example（行号为示意 / illustrative）: `[2026-12-18 10:00:00,INFO,3f2b8c1e-9a7d-4c55-b1e0-2d6a7f9e4b10] docdesk-ui.rs:1818 Settings saved to ...`（1818 为当前源码中的实际行，示例中的 id 为虚构 / 1818 is the current line; the id is made up）

每个执行流程开始时生成一个 UUID，流程内所有日志（包括它派生的线程里的日志）带同一个 trace id。
Each execution flow generates one UUID when it starts; every log line inside it, including lines from threads it spawns, carries that id.

## 调研 / Research

以下事实由读取仓库源码与命令输出得到（from source）。未运行构建或测试。/ Facts below were read from the source and command output (from source). No build or test was run.

| 事实 / Fact | 来源 / Source |
| --- | --- |
| 当前日志格式为 `[日期 时间,LEVEL] 文件名:行号 消息`，不含 trace id | `src/lib.rs`，`__write_log` |
| 调用点通过 `file!()`、`line!()` 取位置 | `src/lib.rs`，`log_at!` 宏 |
| 日志系统（`__write_log` 与宏）不在 `HEAD` 中，是未提交改动（现已在 `02403ca` 提交） | `git show HEAD:src/lib.rs` 中 `macro_rules` 计数为 0 |
| 共 105 处日志调用：lib.rs 19、main.rs 3、update.rs 5、scan.rs 3、docdesk-ui.rs 75 | 按 `log_*!` 宏计数 |
| `main` 入口在 `docdesk-ui.rs` 约 2394 行，首先调用 `install_panic_log()` | `src/bin/docdesk-ui.rs` |
| `uuid` 1.29.3、`tracing` 0.1.45 为 `Cargo.lock` 中的传递依赖；`Cargo.toml` 中均无直接依赖 | `Cargo.lock` 约 3296、3166 行；`Cargo.toml` |
| 项目代码不直接使用 async 运行时；`tokio` 仅为传递依赖 | `Cargo.toml`、`Cargo.lock` |

线程派生点（共 6 处，`src/bin/docdesk-ui.rs`）/ Thread spawns:

* 一次性更新检查（约 863 行）
* 定时更新检查调度循环（约 877 行，每 24 小时一次）
* 扫描线程（约 1187 行，调用 `scan::fingerprint_cancellable`，外层为 `catch_unwind`）
* 文件监听线程（约 1274 行；配置变更在其 `WatcherCommand::Config` 分支处理，约 1470 行）
* 打开发布页（约 2048 行）
* 自测（约 2530 行，仅调试）

没有「配置线程」。/ There is no separate config thread.

UI 请求路由（`src/bin/docdesk-ui.rs` 约 300–331 行）/ UI routes:

* GET：`/app`、`/mermaid.js`、`/tree`、`/file` → `get_response`
* POST：`/op` → `handle_op`；`/lists` → `handle_lists`；其它路径 → `handle_save`

来自知识、未在本次会话中核实（inferred，网络搜索不可用）/ From knowledge, not verified in this session (web search was unavailable):

* `tracing` 的 span 是社区常用的「当前流程上下文」做法；其上下文保存在线程本地存储中，跨线程必须显式传递（例如在新线程中 `enter`/`in_scope` 父 span 的克隆）。
* `tracing` 的 event 携带调用处的 `file` 与 `line` 元数据；用包装宏时需要显式把 `file!()` 和 `line!()` 作为字段传入，否则会指向包装宏所在的文件。

## 选项 / Options

### A. 传递机制 / Propagation mechanism（已决定 / decided by user）

用户在本次探索中选择 **tracing crate（span）**（推荐项）。
The user chose the **tracing crate (span)** (the recommended option).

* 优点 / Pros：社区通用做法；流程上下文由 span 承载，`#[instrument]` 可用；格式化器可统一输出。
* 代价 / Cost：`tracing` 与 `tracing-subscriber` 都会成为 `Cargo.toml` 的新增直接依赖。`tracing` 0.1.45 已在 lock 中（传递依赖），`tracing-subscriber` 不在 lock 中（`grep` 计数为 0）；版本选择待 spec 阶段确定；要写自定义 `FormatEvent` 输出 `[时间,LEVEL,trace_id]`；要处理 `file!()`/`line!()` 来源问题。
* 替代 / Alternative：线程本地变量 + RAII 守卫，不加依赖，等于手写 span 的简化版；用户未选。

### B. 流程边界 / Flow boundaries（已决定 / decided by user）

用户选择 **所有入口**（推荐项）。/ The user chose **all entry points** (recommended).

入口清单 / Entry points (from the source):

1. 启动 / startup（`src/main.rs`、`src/bin/docdesk-ui.rs` 的 `main`）
2. 每次指纹扫描 / each fingerprint scan（扫描线程，约 1187 行，调用 `scan::fingerprint_cancellable`；`src/scan.rs` 的 `full_scan` 另有调用方，待 spec 阶段核实）
3. 文件变化触发的扫描 / scan triggered by a file change（监听线程，约 1274 行，`WatcherCommand::FilesystemChanged`，约 1529 行）。扫描线程由监听线程派生，是否继承监听线程的 id，见待决定项 6
4. 配置变更 / config change（`WatcherCommand::Config`，约 1470 行）
5. 一次性更新检查 / one-shot update check（约 863 行）；定时更新检查调度循环 / periodic update-check loop（约 877–891 行，每 24 小时检查一次：每次检查各自开始一个流程，不能沿用同一个 id）
6. 打开发布页 / open release page（约 2048 行）
7. UI 请求 / UI requests：GET 的 `/app`、`/mermaid.js`、`/tree`、`/file`（`get_response`），POST 的 `/op`、`/lists`、其余路径（`handle_save`）（约 300–331 行）；每个请求开始一个流程
8. 设置页打开与保存 / open and save settings（约 1647–1842 行）
9. 全文视图 / open full view（约 1858 行）
10. 其它 UI 事件，需在 spec 阶段逐一列出 / other UI events to list in the spec: `handle_update_result`（约 2056 行）、托盘图标（约 2109 行）、`UserEvent` 与菜单事件
11. 自定义协议处理函数（全文视图约 1874 行，主窗口约 2503 行）：本次未核实，需在 spec 阶段确认 / custom-protocol handlers: not verified in this brief

### C. 线程之间传递 / Crossing threads（已采纳 / adopted）

建议 / Proposal：每个 `thread::spawn` 在创建线程时捕获父 span，并在新线程中以它进入。
Each `thread::spawn` captures the creator's span and enters it inside the new thread.

### D. 不在任何流程内的日志 / Logs outside any flow（已采纳 / adopted）

例如启动早期、或 panic hook 在未知线程触发时。建议 / Proposal：trace id 显示为 `-`。
Examples: logs before the first flow starts, or a panic hook that fires on an unknown thread. Proposal: show the trace id as `-`.

### E. UUID 来源 / UUID source（已采纳 / adopted）

建议 / Proposal：使用 `uuid` crate 的 v4，并在 `Cargo.toml` 中加直接依赖（lock 中已有 1.29.3）。替代是用 `getrandom` 手写，不推荐。
Proposal: the `uuid` crate, v4, added as a direct dependency (1.29.3 already in the lock). The alternative, hand-written with `getrandom`, is not recommended.

## 待决定项 / Open decisions

每项标注是否需要 ADR（按 AGENTS.md 规则 1）/ Each item says whether it needs an ADR (AGENTS.md rule 1).

| # | 决定 / Decision | 需要 ADR? | 状态 / Status |
| --- | --- | --- | --- |
| 1 | 日志行格式 `[日期时间,LEVEL,trace_id] 文件:行 消息` 作为对外输出格式 | 是 / yes：用户和支持人员会解析 `docdesk.log`，格式一旦被依赖就难改 | 用户在命令参数中指定；ADR 尚未写 / specified by the user in the command args; ADR not written |
| 2 | 用 `tracing` span 承载 trace id（替代自建宏内部实现） | 是 / yes：横切所有日志路径，依赖选择 | 用户已选 / decided by user |
| 3 | 流程边界为「所有入口」（B 节清单） | 否，属于 spec / no, spec-level | 用户已选 / decided by user |
| 4 | 线程之间传递父 span（C 节） | 否 / no（spec 层） | 已采纳 / adopted，由用户决定 / decided by user |
| 5 | 无流程日志显示 `-`（D 节） | 否 / no（spec 层） | 已采纳 / adopted，由用户决定 / decided by user |
| 6 | UUID 用 `uuid` crate v4，作为直接依赖（E 节） | 否 / no | 已采纳 / adopted，由用户决定 / decided by user |
| 7 | 文件变化触发的扫描：每次 `FilesystemChanged` 开一个新的根流程，扫描线程不继承监听循环的 id；监听循环本身不带 id | 否 / no（spec 层） | 已采纳 / adopted，由用户决定 / decided by user |
| 8 | 扫描线程内 `catch_unwind` 捕获的 panic：panic hook 读取当前线程的 span；`catch_unwind` 位于 span 之内；span 已结束则显示 `-` | 否 / no | 已采纳 / adopted，由用户决定 / decided by user |
| 9 | 提交现有日志系统：已在分支 `feat/log-trace-id` 提交为 `02403ca`（不含简报），再在其上加 trace id | 否 / no（工作流决定） | 已决定 / decided by user；已完成 / done |

## 不做的事 / Out of scope

* 不改动 `log_*` 宏的调用点名称：105 处调用保持不变，只改内部实现与格式化器。
* 不改变日志级别的判断逻辑（`LOG_LEVEL` 原子变量）与计时日志开关。
* 不改变日志文件轮转（5 MB → `docdesk.log.old`）。

## 验证计划 / Verification plan（尚未执行 / not yet run）

* 单元测试：格式化器输出符合 `[时间,LEVEL,uuid] 文件:行 消息`；无流程时为 `-`。
* 集成：一次保存或一次扫描的日志行 trace id 相同；派生线程的日志带父流程的 id。
* 运行 `cargo test` 与 `cargo build`（尚未执行）。

## 调研的局限 / Limits of the research

* 没有运行构建或测试。`tracing-subscriber` 已核实不在 `Cargo.lock` 中，需要新增依赖并确认其版本可用。
* 未联网核实 `tracing` 的最新文档（网络搜索不可用）。
