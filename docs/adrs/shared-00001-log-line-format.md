---
id: ADR-shared-00001
title: "日志行格式采用 [日期时间,LEVEL,trace_id] 文件名:行号 消息"
status: accepted
scope: shared
applies-to: ["src/lib.rs", "src/trace.rs"]
decision-makers: ["Vince Ding"]
revision: 2
superseded-by: null
---

# ADR-shared-00001: 日志行格式采用 [日期时间,LEVEL,trace_id] 文件名:行号 消息

## Context and Problem Statement

日志目前每行只有时间、级别、文件名和行号，无法把同一次执行流程（一次扫描、一次保存、一次更新检查）的日志串起来。
需要在每行加入 trace id，并确定最终的行格式。日志文件 `docdesk.log` 由用户和支持人员直接阅读，也可能被工具解析，因此格式一旦被依赖就难以更改。

本决定只规定输出格式，不规定 trace id 如何产生或如何传递；后者见 ADR-shared-00002。

## Decision Drivers

* 普通文本编辑器中可以直接阅读，不需要专门工具。
* 可以按 trace id 做 `grep`，把同一流程的日志串起来。
* 保留现有的字段顺序（时间、级别、文件名、行号、消息），让已经习惯现有格式的人不会困惑。
* 没有流程上下文的日志也要有固定位置的字段，便于按列解析。

## Considered Options

* 方案 A：`[日期时间,LEVEL,trace_id] 文件名:行号 消息`
* 方案 B：JSON Lines
* 方案 C：trace id 放在消息末尾

## Decision Outcome

Chosen option: "方案 A：`[日期时间,LEVEL,trace_id] 文件名:行号 消息`", because 它只在现有格式的方括号内增加一个字段，既保留可读性，又能用 `grep` 按 trace id 过滤。trace id 位于固定位置，便于按列解析。

具体约定：

* 日期时间沿用现有格式 `%Y-%m-%d %H:%M:%S`。
* LEVEL 为 `ERROR`、`WARN`、`INFO`、`DEBUG` 之一。
* trace id 为 UUID 文本形式；不在任何流程内的日志，trace id 位置写 `-`。
* 文件名只取文件名部分（不含目录），行号来自调用点的 `line!()`。

### Consequences

* Good, because 普通文本中可读，`grep <uuid>` 即可取出一个流程的全部日志。
* Good, because 现有的 `[日期时间,LEVEL]` 前缀只增加一个字段，阅读习惯基本保持不变。
* Bad, because 多行消息（例如 panic 的回溯）只有第一行带有完整前缀，后续行仍需按行规则特殊处理。
* Bad, because 方括号内以逗号分隔，若消息中出现换行，按行切分仍可能出错；这是现有格式已有的限制，本决定不解决。

### Confirmation

Not checked yet. 计划在 spec 与 build 阶段增加单元测试：格式化器输出符合上述模式；无流程时输出 `-`。

## Pros and Cons of the Options

### 方案 B：JSON Lines

* Good, because 机器解析最可靠，字段名明确，不受消息中逗号和换行影响。
* Bad, because 普通文本阅读体验差，每行都要读 JSON 转义后的消息。
* Bad, because 改变了现有日志风格，已有的阅读习惯和手工检索方式都会失效。

### 方案 C：trace id 放在消息末尾

* Good, because 前缀保持与现有格式完全一致。
* Bad, because trace id 位置不固定，按列检索或视觉扫描都困难。
* Bad, because 多行消息中 trace id 会落在最后一行，较难与流程对应。

## More Information

* 提出者：Claude Haiku 5.5（代理），依据用户在 `/ddd-explore` 参数中指定的格式：`[日期时间,LOG Level,traceid]产生这条log的文件名:产生这条log的行号 具体log message`。
* 用户指定的部分：格式本身，由用户在命令参数中给出。
* 由代理增加、用户未明确要求的部分：`-` 作为无流程时的占位符（用户在简报中采纳了该建议）；行尾不附加任何字段。
* 决定人：Vince Ding，于 2026-12-18 接受方案 A（原样，未修改）。
* 相关简报：`docs/designs/log-trace-id/brief.md`。

## Revisit when

* 日志被外部工具大规模解析，且逗号或换行造成的解析错误成为实际问题。
* 需要在日志中加入 trace id 以外的结构化字段（例如线程名、耗时）。

## Revisions

* r1, 2026-12-18, initial. Proposed by Claude Haiku 5.5 (agent); accepted by Vince Ding on 2026-12-18.
* r2, 2026-12-18, applies-to adds `src/trace.rs`, where the format is implemented (review finding 8). Chosen option and problem unchanged. Decided by Vince Ding.
