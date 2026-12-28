---
id: ADR-shared-00006
title: "产品更名为 DocGrove"
status: accepted
scope: shared
applies-to: ["**"]
decision-makers: ["Vince Ding"]
revision: 1
superseded-by: null
---

# ADR-shared-00006: 产品更名为 DocGrove

## Context and Problem Statement

DocDesk 在网上重名很多：GitHub 上同名仓库 67 个，另有多个同名文档/办公产品，用户检索、传播与辨识本项目都受影响。名称同时是公开接口：它出现在 GitHub 仓库地址、Cargo 包名 `docdesk`/`docdesk-cli`、配置文件名 `docdesk.toml`、macOS 应用名、发布页以及用户数据目录中，一经发布难以回退。Vince Ding 于 2026-12-28 要求起草 ADR 评估替代名称，并于同日选定 DocGrove。

## Decision Drivers

* 降低与既有产品的重名：GitHub 同名仓库尽量少，crates.io、npm 等命名空间尽量可用。
* 名称贴合用途：本地文档浏览与编辑、多根目录索引、Markdown/HTML 预览。
* 中文、英文、日文用户都容易读出和记住；短，便于同时作为仓库名、命令名和应用名。
* 改名成本可控，不要求改动与名称无关的核心功能。
* 不利影响可处理：旧链接与旧用户数据的过渡方案能在后续 spec 中交代。

## Considered Options

* A. DocFold
* B. DocGrove
* C. FolioLeaf
* D. LeafDesk
* E. 保留 DocDesk

## Decision Outcome

Chosen option: "B. DocGrove", because 它在辨识度与产品语义之间最均衡：GitHub 同名仓库只有 1 个（2 star），是候选中最少的；crates.io 与 npm 均无同名；Grove 对应“文档林”，与多根目录索引、文件夹树的产品形态呼应。

### Consequences

* Good, because GitHub 同名仓库极少（1 个，2 star），在候选名称中辨识度最高。
* Good, because crates.io 无同名 crate，npm 无同名包，命名空间可用。
* Good, because “文档林”与多目录索引、文件夹树的产品形态有对应。
* Good, because 7 个字母，长度与 `docdesk` 相同，便于同时用作仓库名、命令名与应用名。
* Bad, because `docgrove.com` 已被注册且 DNS 可解析，可能已有实际站点，域名不能作为配套资产。
* Bad, because Grove 一词与文档的关联偏比喻，中文用户不易直接联想，对外解释成本高于 DocFold。
* Bad, because 未做商标与 macOS App Store 重名检索；长尾重名风险未进一步核查。

### Confirmation

Review。名称写入本 ADR 后由后续 spec 与实现引用；实施前复查 GitHub、crates.io、npm 的同名可用性，无 validator 规则。

## Pros and Cons of the Options

### A. DocFold

* Good, because GitHub 同名仓库只有 12 个，最大 19 star；相比 DocDesk 的 67 个大幅减少。
* Good, because crates.io 与 npm 均无同名。
* Good, because 与 `docdesk` 等长、只换后半段，与多根目录折叠树、按需展开的核心交互呼应。
* Bad, because `docfold.com` 已被注册（当前不做 DNS 解析），域名同样不能作为配套资产。
* Bad, because GitHub 同名仓库数量（12 个）明显多于 DocGrove（1 个），辨识度不如后者。

### C. FolioLeaf

* Good, because 已有 GitHub 同名仓库仅 4 个（均 0 star），品牌感最强。
* Good, because folio（书页）+ leaf（叶）在浏览/阅读场景里意象清晰，适合面向用户的展示名。
* Bad, because 9 个字母，偏长，作为命令行入口、仓库名和口语传播都不如 7 字母的名称。
* Bad, because `folioleaf.com` 已被注册且 DNS 可解析。
* Bad, because 组合词较长，中英日拼读与拼写易出错。

### D. LeafDesk

* Good, because 继承现有 Desk 后缀，品牌延续直观；GitHub 同名仓库仅 5 个（最大 11 star）。
* Good, because crates.io 与 npm 同名均未注册。
* Bad, because Leaf 在文档工具语境里更易联想到电子表格库、Leaflet 或框架名，功能指向不如 Grove 明确。
* Bad, because `leafdesk.com` 已被注册且 DNS 可解析。
* Bad, because 与现有名称中的 “desk” 形象重复，减少了更名的区分度。

### E. 保留 DocDesk

* Good, because 零改名成本：仓库地址、Cargo 包名、配置文件名、数据目录和已有发布链接都不变。
* Good, because 不打断现有用户升级，无需迁移收藏/最近文档等本地数据。
* Bad, because 重名问题未解决：GitHub 有 67 个同名仓库，且网上已有多个同名文档/办公产品，检索与辨识困难持续存在。
* Bad, because 越晚更名，已分发的配置、数据与外部引用越多，代价越大。

## More Information

* 由 pi (deepseek-v4.1-flash-economy) agent 依据 Vince Ding 于 2026-12-28 的指示起草；候选名称与重名数据由该 agent 检索所得，未额外添加方向。
* 检索方法（2026-12-28）：GitHub 仓库搜索 `"<name> in:name"`、crates.io API `/api/v1/crates/<name>`、npm registry `/ <name>`、`.com` 域名 Verisign RDAP 与 DNS 解析检查。未做商标检索和 macOS App Store 重名检索。
* Vince Ding (`@vince6799`) 于 2026-12-28 决定选 B. DocGrove，否决 A. DocFold、C. FolioLeaf、D. LeafDesk、E. 保留 DocDesk。
* DocGrove 的实查数据（2026-12-28）：GitHub 同名仓库 1 个（`parmeetkxur/DocGrove`，2 star）；crates.io 404（无此 crate）；npm 404（无此包）；`docgrove.com` RDAP 有注册记录且 DNS 可解析。

## Revisit when

* 出现 DocGrove 的已发布同名文档软件、商标或法律障碍。
* 更名方案确定需要改变改名范围或时间点，例如保留兼容别名。

## Revisions

* r1, 2026-12-28, initial. Proposed by pi (deepseek-v4.1-flash-economy) agent; accepted by Vince Ding on 2026-12-28.
