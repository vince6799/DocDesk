---
id: ADR-shared-00007
title: "更名在当前仓库原地进行，不新建仓库"
status: accepted
scope: shared
applies-to: ["**"]
decision-makers: ["Vince Ding"]
revision: 1
superseded-by: null
depends-on: [ADR-shared-00006, ADR-update-check-00001]
---

# ADR-shared-00007: 更名在当前仓库原地进行，不新建仓库

## Context and Problem Statement

ADR-shared-00006 已选定新名称 DocGrove，接着要决定更名承载在哪个仓库上。Vince Ding 在提出改名评估时指出“也可能需要新的 repo”。当前仓库 `vince6799/DocDesk` 已承载 90 余个 pull request、多次 release、issue 历史与更新检查使用的 `releases/latest` 地址（ADR-update-check-00001），改名方式会直接影响这些资产与外部链接的去留。

## Decision Drivers

* 保留已有 issue、pull request、release 资产与 GitHub star 等历史资产。
* 避免同时维护两份仓库、两套发布流水线与两处 issue。
* 旧链接（发布页、README 中的地址、用户 clone 地址）在过渡期仍可用。
* 改动集中、可回滚，不引入与更名无关的新基础设施。

## Considered Options

* A. 在当前仓库原地更名：重命名 GitHub 仓库并同步改代码与发布中的名称标识
* B. 新建仓库，旧 DocDesk 仓库归档为只读
* C. 只改应用展示名与 README，仓库与包名继续用 docdesk

## Decision Outcome

Chosen option: "A. 在当前仓库原地更名：重命名 GitHub 仓库并同步改代码与发布中的名称标识", because 它保留全部 issue、pull request、release 资产与 star，且 GitHub 为新旧仓库保留地址重定向，发布流水线只需改一处。

具体落地：GitHub 仓库 `vince6799/DocDesk` 原地重命名为 `vince6799/DocGrove`，仓库名、Cargo 包名、应用名、配置文件名与数据目录按同一份计划一起改；代码中的仓库地址（如更新检查与 README 下载链接）同步改为新仓库名。数据迁移与兼容行为留给后续 `ddd-spec`。

### Consequences

* Good, because 全部 issue、pull request、release 资产、star、fork 与关注者随仓库保留，历史不断裂。
* Good, because GitHub 会为旧仓库地址与新地址保留重定向，README、发布页和既有 clone 地址在过渡期仍可访问。
* Good, because 发布流水线、GitHub Actions 与 `releases/latest` 路径只改一处仓库名，无需新建或迁移基础设施。
* Bad, because 旧链接并非处处重定向：本地 remote、部分包管理器与镜像缓存中的地址需要手动更新。
* Bad, because 仓库名、Cargo 包名、应用名与数据目录需要按同一份计划一起改，否则会出现名称不一致的中间状态。
* Bad, because 更名不可逆地继承旧仓库的 issue 编号与 release tag 历史，外部引用无法完全消失。

### Confirmation

Review。仓库更名后由维护者检查旧仓库 URL 是否重定向到新地址、发布流水线与更新检查是否仍可用；无 validator 规则。

## Pros and Cons of the Options

### B. 新建仓库，旧 DocDesk 仓库归档为只读

* Good, because 新仓库从干净历史开始，名称、README 与首批 release 一致，没有历史包袱。
* Good, because 旧仓库可作为归档保留完整旧信息，不修改旧仓库的任何内容。
* Bad, because 是否保留 star、watch、fork、issue 与 pull request 无法复制，社区资产等于清零。
* Bad, because 需要迁移或重建发布流水线、issue 与标签体系，并同步改 README 与更新检查地址，维护成本高于原地更名。
* Bad, because 至少有一段时间要维护两个仓库与两处入口，发布、issue 处理容易分流。

### C. 只改应用展示名与 README，仓库与包名继续用 docdesk

* Good, because 改动最小：无需改仓库、Cargo 包名、配置文件名与数据目录，现有用户零成本升级。
* Good, because 可随时回退，不影响发布流水线与外部链接。
* Bad, because 名称仍分裂：仓库名、包名、配置文件名与 CLI 继续是 docdesk，与网上同名仓库的重合问题只解决了展示层面。
* Bad, because 用户看到的 `docdesk`（配置、日志、安装命令）与产品名不一致，长期形成两套称呼，加重理解成本。
* Bad, because 若日后仍需统一命名，届时仍要做一次完整更名，前期只改展示名的工作部分作废。

## More Information

* 由 pi (deepseek-v4.1-flash-economy) agent 依据 Vince Ding 于 2026-12-28 的指示起草；新仓库选项来自该指示中“也可能需要新的 repo”的提示，未额外添加其他方向。
* 当前仓库 `vince6799/DocDesk` 的历史资产数量（90 余个 pull request、多次 release、更新检查 `releases/latest` 地址）来自仓库与 README 实查。
* 决策由 Vince Ding 于 2026-12-28 作出：选 A. 在当前仓库原地更名，否决 B 新建仓库与 C 只改展示名。
* 仓库重命名目标为新名称 DocGrove（ADR-shared-00006）；GitHub 对旧仓库地址保留重定向。

## Revisit when

* 需要拆分仓库所有权、对外转移仓库，或未来策略明确要求新仓库从头发布。
* GitHub 取消旧仓库地址重定向，或原地更名后发布流水线出现无法修复的问题。

## Revisions

* r1, 2026-12-28, initial. Proposed by pi (deepseek-v4.1-flash-economy) agent; accepted by Vince Ding on 2026-12-28.
