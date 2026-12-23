---
id: ADR-shared-00005
title: "AI 模型参与编写的提交追加 Co-Authored-By 署名"
status: accepted
scope: shared
applies-to: ["**"]
decision-makers: ["Vince Ding"]
revision: 1
superseded-by: null
---

# ADR-shared-00005: AI 模型参与编写的提交追加 Co-Authored-By 署名

## Context and Problem Statement

仓库中的大量提交由 AI 模型（Codex、Claude、GLM 等）代写或代为整理。Git 的 Co-Authored-By trailer 可以把这类参与记入提交元数据，但仓库至今没有统一约定：有的提交带 `Co-Authored-By`，有的不带；模型没有自己的邮箱时，各次提交填写占位邮箱的方式也不一致。用户于 2026-12-23 提出统一约定，需要一个明确的规则让所有人与 agent 共同遵守。

## Decision Drivers

* AI 参与的提交可以追溯到具体的模型。
* 模型通常没有可公开联系的邮箱；署名需要一个稳定的替代地址。
* GitHub 把 trailer 中的地址识别为共同作者并显示在提交页。
* 规则要能让人类贡献者和 AI agent 同样机械地执行。

## Considered Options

* A. 追加 `Co-Authored-By: <模型名> <邮箱>`，模型没有自己的邮箱时使用仓库所有者的账户邮箱
* B. 不做任何署名约定
* C. 模型没有邮箱时使用占位邮箱（如 `noreply@<模型厂商域>`）

## Decision Outcome

Chosen option: "A. 追加 `Co-Authored-By: <模型名> <邮箱>`，模型没有自己的邮箱时使用仓库所有者的账户邮箱", because it keeps the trace to the model while giving every trailer a working address owned by the repository owner; GitHub therefore renders a real profile instead of a dead placeholder.

具体约定：

* 凡是改动由 AI 模型编写或驱动产生的提交，提交信息末尾追加一行 trailer：`Co-Authored-By: <模型名> <邮箱>`。
* 模型有自己的公开邮箱时使用该邮箱；没有时使用所有者的 GitHub 账户邮箱（本仓库为 `vince6799@gmail.com`）。
* 该约定适用于本仓库所有分支上的提交，人类提交者只在自己参与时照常署名。

### Consequences

* Good, because 提交历史能区分人与模型的工作，便于后续审查和追责。
* Good, because GitHub 把共同作者显示在提交页，署名可见。
* Bad, because 模型名与邮箱组合并非真实联系渠道，不同模型会写出格式各异的署名，历史中不完全一致。
* Bad, because 所有者更换账户邮箱后，约定指向的地址随之改变，旧提交不会回填。

### Confirmation

Review。提交信息在 pull request review 中人工检查；没有自动化校验。

## Pros and Cons of the Options

### B. 不做任何署名约定

* Good, because 提交信息保持最短，无需维护约定。
* Bad, because 无法从历史分辨哪些改动出自模型，审查和回溯失去依据。

### C. 模型没有邮箱时使用占位邮箱（如 `noreply@<模型厂商域>`）

* Good, because 每个模型仍有一个"专属"地址，形式上更像真实身份。
* Bad, because 占位地址收不到邮件也对应不到人，出了问题没有可联系的负责人；厂商域名还可能随模型更名而失效。

## More Information

* 由 zhipu/glm-5.3-flash agent 依据 Vince Ding 2026-12-23 的指示起草；决策内容（trailer 格式、邮箱回退到所有者账户邮箱）均来自该指示，起草中未额外添加其他内容。
* Vince Ding (`@vince6799`) 于 2026-12-23 合并 pull request #63，接受本 ADR。

## Revisit when

* 所有者更换 GitHub 账户邮箱，或所用模型开始提供稳定的身份邮箱。

## Revisions

* r1, 2026-12-23, initial. Proposed by zhipu/glm-5.3-flash agent; accepted by Vince Ding on 2026-12-23.
