---
title: "日志与 trace id"
owner: "@vince6799"
decisions: ["ADR-shared-00001", "ADR-shared-00002"]
---

# 日志与 trace id

## Intent

每行日志都带有所属执行流程的 trace id，使同一次执行（一次启动、一次扫描、一次保存、一次更新检查）的日志可以用同一个 id 串起来。
目标是事后排查时，用一个 id 就能取出一次流程的全部日志，包括它派生的后台线程产生的日志。

## Scope

In scope：

* 日志行的文本格式。
* 执行流程的边界，以及每个流程的 trace id 的生成与传递。
* 后台线程和 panic 产生的日志如何归属到流程。

Not in scope：

* 日志级别的判断逻辑、计时日志开关、日志文件轮转（现有行为，不改变）。
* 日志内容本身（各处的消息文字）。

## Behaviour

### 每行日志都带有所属流程的 trace id

日志行的格式由 ADR-shared-00001 规定。流程内的日志行必须带有该流程的 trace id；流程外的日志行显示 `-`。

#### BHV-logging-001: 流程内的日志行带有该流程的 trace id

- Status: active
- Given: 一个执行流程已经开始，其 trace id 为 T
- When: 该流程内写入一行日志
- Then: 输出的这一行形如 `[<YYYY-MM-DD HH:MM:SS>,<LEVEL>,T] <文件名>:<行号> <消息>`，其中 T 与该流程的 trace id 相同

#### BHV-logging-002: 流程外的日志行显示占位符

- Status: active
- Given: 没有任何执行流程处于活动状态
- When: 写入一行日志
- Then: 输出的这一行的 trace id 字段为 `-`

### 每个流程有自己的 trace id

每个执行流程在开始时生成一个新的 UUID v4，不同流程之间不复用。

#### BHV-logging-003: 连续的两个流程使用不同的 trace id

- Status: active
- Given: 两个执行流程先后运行，例如两次连续的保存请求
- When: 每个流程各写入一行日志
- Then: 两行日志的 trace id 不同，且都是 UUID 文本形式

### 派生线程继承父流程的 trace id

#### BHV-logging-004: 派生线程中的日志使用父流程的 trace id

- Status: active
- Given: 一个执行流程（trace id 为 T）派生了一个后台线程
- When: 该线程写入一行日志
- Then: 这一行的 trace id 为 T

### 文件变化触发的扫描开始新的流程

#### BHV-logging-005: 文件变化触发的扫描使用新的 trace id

- Status: active
- Given: 监听线程检测到一次文件变化，并启动扫描
- When: 监听线程本身写入一行日志，且扫描线程写入一行日志
- Then: 监听线程的日志行 trace id 为 `-`；扫描线程的日志行 trace id 为一个新的 UUID，且与监听线程的 trace id 不同

### panic 的日志归属于发生 panic 的流程

#### BHV-logging-006: 扫描线程中的 panic 带有该流程的 trace id

- Status: active
- Given: 一个执行流程（trace id 为 T）的扫描线程发生 panic，并被 `catch_unwind` 捕获
- When: panic 钩子写入日志
- Then: 该日志行的 trace id 为 T

### 日志级别与输出位置保持不变

#### BHV-logging-007: 低于设定级别的日志不输出

- Status: active
- Given: 日志级别设为 `info`
- When: 写入一行 `DEBUG` 级别的日志
- Then: 该行不出现在标准错误输出或日志文件中

## Choices

- ADR-shared-00001：日志行格式 `[日期时间,LEVEL,trace_id] 文件名:行号 消息`，以及无流程时的 `-`。
- ADR-shared-00002：trace id 由 `tracing` crate 的 span 承载，格式化器从 span 读取。
- spec-level: 流程边界取「所有入口」（启动、扫描、文件变化、配置变更、更新检查、打开发布页、UI 请求、设置、全文视图、其它 UI 事件）。由用户在探索阶段选择，入口清单在简报中，不写成 ADR，因为它只是实现范围，可以随代码调整。
- spec-level: trace id 的生成使用 `uuid` crate 的 v4，并作为直接依赖加入 `Cargo.toml`。版本号在 build 阶段确定。
- spec-level: 需要沿用流程的派生线程使用 `spawn_in_flow`，它在创建线程时捕获父 span 并在新线程中进入它（例如打开发布页）。后台任务使用 `spawn_flow`，每次执行开始新的流程（扫描、更新检查）。监听线程与更新调度线程是长期运行的后台循环，不属于任何流程，使用普通线程，其日志显示 `-`（见 BHV-logging-005）。由用户采纳简报建议，并在审查后确认例外（审查发现 2）。
- spec-level: 文件变化触发的扫描开始新的根流程，不继承监听线程的 trace id；监听循环本身的日志显示 `-`。由用户采纳简报建议。
- spec-level: panic 钩子读取发生 panic 的线程当前的 span；若 span 已结束，显示 `-`。由用户采纳简报建议。
- spec-level: 启动流程 `startup` 在进入事件循环（GUI）或监听循环（CLI）之前结束；之后每个事件或每次定时检查各自开始流程，因此启动流程不覆盖运行期的日志。启动流程结束后，既不在事件回调中、也不在任何流程中的主线程日志显示 `-`（BHV-logging-002）。由用户在审查后确认（审查发现 1、2）。
- spec-level: 每次后台指纹扫描开始时输出一行 INFO 日志 `Background fingerprint scan started (generation N)`，用于在日志中标记扫描的开始；它的 trace id 由 BHV-logging-005 的运行时测试检查。这是对 spec 的补充说明，不改变行为的 Given/When/Then。由用户在审查后确认保留（审查发现 2）。

## Acceptance

1. 上述 BHV-logging-001 至 BHV-logging-007 在 build 阶段都有对应的测试，且测试名称或注释引用其 ID。
2. 调用点的宏名称（`log_info!` 等）保持不变，现有调用点不需要修改即可通过编译。
3. 日志行格式与 ADR-shared-00001 的文本一致。
