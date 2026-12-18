---
id: ADR-shared-00002
title: "用 tracing crate 的 span 承载每个执行流程的 trace id"
status: accepted
scope: shared
applies-to: ["src/**", "Cargo.toml"]
decision-makers: ["Vince Ding"]
revision: 2
superseded-by: null
---

# ADR-shared-00002: 用 tracing crate 的 span 承载每个执行流程的 trace id

## Context and Problem Statement

每个执行流程（启动、索引扫描、文件变化扫描、更新检查、UI 请求等）开始时要生成一个 UUID，流程内的所有日志（包括它派生的线程中的日志）都要带上这个 id。
项目的日志由自建宏 `log_*!` 输出，现有约 105 处调用，并通过 `file!()`、`line!()` 取得调用位置。

本决定只规定 trace id 承载在哪里、如何在线程之间传递；日志行的文本格式由 ADR-shared-00001 规定。

## Decision Drivers

* 同一流程的 trace id 必须在该流程内的每一行日志中一致，包括派生线程中的日志。
* 尽量不改动约 105 处日志调用点的代码。
* 使用 Rust 生态中常见的做法，便于后续维护者理解。
* 依赖的增加应当可控，且版本可以核实。

## Considered Options

* 方案 A：用 `tracing` crate 的 span 承载 trace id
* 方案 B：自己实现线程本地变量加 RAII 守卫，不增加依赖
* 方案 C：每个函数显式增加 `trace_id` 参数

## Decision Outcome

Chosen option: "方案 A：用 `tracing` crate 的 span 承载 trace id", because span 本身就是「当前流程上下文」的标准表达，跨线程传递有明确的 API，与 Rust 生态的常见做法一致。日志调用点保持现有宏名称，只改宏的内部实现，因此调用点代码基本不需要改动。

具体约定（实现细节在 spec 阶段确定）：

* 每个流程入口创建一个带 `trace_id` 字段的 span；入口在 `src/` 中的各处（见简报的入口清单）。
* 派生线程分三类，并通过 `trace` 模块的函数创建：
  * 需要沿用父流程的线程（例如打开发布页）用 `spawn_in_flow`：在创建线程时捕获父 span，并在新线程中进入它。
  * 每次执行都是独立流程的后台任务（例如扫描、更新检查）用 `spawn_flow`：在新线程中开始一个新的流程，不沿用父流程的 trace id。
  * 长期运行的后台循环（监听线程、更新调度线程）用普通线程：它不属于任何流程，其日志显示 `-`。
* 格式化器从当前 span 的作用域中读取 `trace_id`；没有 span 时输出 `-`。
* `file!()` 与 `line!()` 由包装宏显式作为字段传入，使输出的文件名和行号仍指向调用点，而不是包装宏所在的文件。
* 依赖：新增 `tracing` 与 `tracing-subscriber` 为 `Cargo.toml` 的直接依赖；`uuid` 作为直接依赖生成 UUID v4。版本号在 spec 阶段确定。

### Consequences

* Good, because span 的传递、进入、退出由 `tracing` 管理，减少手工维护的错误。
* Good, because 调用点的宏名称不变，改动集中在日志模块内部。
* Good, because 将来可以直接使用 `#[instrument]` 等 `tracing` 的功能。
* Bad, because 新增两个直接依赖；`tracing-subscriber` 当前不在 `Cargo.lock` 中（已核实），编译时间会增加。
* Bad, because 需要编写自定义格式化器，并处理 `file!()`、`line!()` 的来源问题，实现量比方案 B 大。

### Confirmation

Not checked yet. 计划用单元测试验证格式化器从 span 中读取 trace id；用集成测试验证派生线程的日志带有父流程的 id。

## Pros and Cons of the Options

### 方案 B：自己实现线程本地变量加 RAII 守卫，不增加依赖

* Good, because 不增加依赖，改动最小，容易理解。
* Bad, because 本质上是 `tracing` span 的简化版，需要自己维护跨线程传递、嵌套流程和守卫的正确性。
* Bad, because 与 Rust 生态的常见做法不一致，以后接入其它工具时需要额外适配。

### 方案 C：每个函数显式增加 `trace_id` 参数

* Good, because 数据流最显式，没有隐藏状态。
* Bad, because 需要修改几十个函数签名，并且要穿过多层调用，侵入性最大。
* Bad, because 后台线程的闭包也要显式携带参数，容易遗漏。

## More Information

* 提出者：Claude Haiku 5.5（代理），在 `/ddd-explore` 中列出三种传递方式并给出推荐。
* 用户决定：用户在探索阶段选择「tracing crate（span）」（推荐项），即方案 A。
* 用户决定：用户在简报中采纳了「线程之间传递父 span」「无流程时显示 `-`」「UUID 用 `uuid` crate v4」「文件变化开新的根流程」「panic hook 读取当前线程的 span」等建议。这些是 spec 层的细节，未写成 ADR。
* 决定人：Vince Ding，于 2026-12-18 接受方案 A（原样，未修改）。
* 相关简报：`docs/designs/log-trace-id/brief.md`。

## Revisit when

* `tracing` 的 span 模型在本项目的同步线程使用中出现明显问题，例如派生线程的 id 传递频繁出错。
* 依赖体积或编译时间成为实际问题，且可以用更轻的方案替代。

## Revisions

* r1, 2026-12-18, initial. Proposed by Claude Haiku 5.5 (agent); accepted by Vince Ding on 2026-12-18.
* r2, 2026-12-18, the thread convention of r1（「每个 `thread::spawn` 都捕获父 span」）改为三类派生线程：`spawn_in_flow`、`spawn_flow`、普通线程（长期循环）。传递机制（tracing span）不变。Decided by Vince Ding（审查发现 2）。
