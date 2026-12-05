# 测试与测试证据维护

本文说明工具测试边界、本仓库的测试证据覆盖和快照维护。相关流程见[测试设计](../skills/test-design/SKILL.md)、[Case 审查与维护](../skills/test-evidence-review/SKILL.md)及 [Gate 执行](gate-execution.md)。

## 工具 CLI 与 Git fixture 测试边界

`bun run test:<tool>` 是工具行为与分发边界的稳定重跑入口。精确原生测试节点用于定向验证与诊断。日常验收按任务选择 [Gate 范围](gate-execution.md#权威-vibe-门禁)。

按待证明契约选择最小充分边界：规则矩阵使用领域/API，来源读取、文件系统身份、Git 历史/index/worktree 和恢复使用必要真实状态，命令接线使用 CLI，分发消费使用生成物。每个上层测试应说明降层后会丢失的不可替代观察；边界数量与执行成本分别报告，不以标签或数量代替证明。fixture-only、Git 与 CLI 支持按职责分离，顶层 import 也是实际输入；收窄 Gate 订阅前须核对完整加载闭包。

1. CLI 的参数组合、领域错误、文本/JSON 输出和退出结果在源码入口测试。入口可以接收局部 `argv`、工作目录和 stdout/stderr writer，但这些测试参数不建立新的公开 SDK。
2. 真实 Node smoke 聚焦分发边界：已安装/分发制品启动、真实 argv 解析、stdout/stderr 分流、退出状态和模块解析；参数矩阵由源码入口承接。同进程 CLI 测试与真实 Node 子进程分别报告。
3. 需要固定 Git 基线的测试在其测试 owner 下提交普通原始 fixture 文件树，而不是提交 `.git/`、bundle、可变工作区或绝对路径。启动 helper 复制该树到 case 私有目录，执行真实 `git init`、固定本地配置、`add` 和基线 `commit`；fixture 原始树是长期输入，helper 是唯一初始化路径。
4. 并行 case 不共享可变 Git 状态：只读查询可以复用只读模板；index、worktree、refs、config、lock 或恢复路径分别使用其隔离所需的私有状态。只有至少两个实际 consumer 共享同一初始化不变量时，才将最小 bootstrap helper 放入 `tools/shared/tests/`。

## 测试证据账本

本仓库的账本覆盖 `test:*` 稳定入口中的全部最小原生测试节点，每个节点可独立选择、单独报告。一个 Case 可以承接同一测试意图下的多个节点。Case 正文与派生索引位于 `docs/test-evidence/`，结构、字段和查询语义见 [Case 账本契约](../skills/test-evidence-review/references/catalog-contract.md)。

### 按任务选择入口

| 任务 | 入口与结论 |
| --- | --- |
| 验证被测行为 | 按受影响行为运行 `bun run test:<tool>` 或选择对应 Gate scope。只改被测实现时，按该领域行为验收。 |
| 查询、校验或更新账本 | 使用 `bun run test-evidence -- <command>`，其中 `check` 校验 Case 与索引。编辑 Case 后用 `bun run sync:test-evidence-catalog` 重建派生索引。 |
| 核对全库测试实体与 Case 的覆盖 | 新增、删除、改名或移动原生测试节点，或改动 Case 引用、平台声明时，运行 `bun run check:test-evidence-catalog`。`test-evidence`、`repository-material` scope 和完整 Gate 均包含此项。 |
| 验证项目快照、引用检查或迁移实现 | `bun run test:test-evidence-project` 运行项目夹具测试。`test-evidence-project` scope 选择这些行为检查，需要核对实际全库覆盖时再运行目录检查。 |
| 交接本机实体快照 | `bun run snapshot:test-evidence -- --output <new-file>` 在起止来源复核后写入新文件。 |

### 项目快照与覆盖检查

项目按 `package.json` 的稳定测试入口采集节点。JavaScript/TypeScript 实体来自 Bun 的注册结果，行为测试使用入口声明的 Bun 或原生 Node。Cargo 针对 `test:record-rust` 的固定命令核对 metadata 中的 target，再用测试程序 `--list` 枚举（含 ignored 节点，以 target 与完整名称区分，范围限于测试程序）。缺失 target、空集合或采集失败会阻断。快照格式和独立的 `expectedSource` 契约见[实体快照与集成接口](../skills/test-evidence-review/references/snapshot-and-api.md#实体快照与引用检查)。

1. `check:test-evidence-catalog` 先校验 Case 与索引，索引校验时独立复读 Case 来源。再从本机平台、工具链及工作树的测试输入计算快照 revision。输入包括平台声明和 Cargo 源目录中被 Git 忽略的文件。额外的 Cargo 采集排除该目录下的 `target/` 与 `delivery/`。
2. 目录检查可以从 `.log/vibe-check/cache/test-evidence-snapshots-v1/<revision>.json` 读取实体集合。只有结构有效、完整且与独立来源一致的快照可以复用，否则重新枚举。
3. 命中和重建均在读取平台声明和取得实体清单后复核来源 revision。两次指纹一致时，依据已验证的 Case 和实体清单检查双向覆盖及平台声明。重建结果通过来源复核和覆盖检查后才尝试发布本地实体缓存。

### 目录检查计时

成功输出的 `cache` 为 `hit` 或 `rebuild`。`fingerprint-before` 和 `fingerprint-after` 分别计量实体缓存读取或重建前、最后一次测试输入读取后的来源指纹耗时。`enumeration` 只计量重建时的实体采集，命中时输出 `skipped`。目录命令的总耗时还包含 Case、索引、覆盖判断和缓存操作。门禁内定位该命令的输出见 [Gate 运行结果与诊断](gate-runtime.md)。

### 平台限定节点

`scripts/test-evidence/platform-entities.json` 声明平台限定 Cargo 节点的 locator（原生目标与完整测试名）及所属平台。Case 引用的 ID 由 Cargo 枚举和声明按同一规则派生。只有平台限定节点新增、删除、改名、移动目标或改变所属平台时才更新声明。

本地只校验本机快照与 Case：所有本机枚举节点均须有 Case；未知引用、本平台声明未枚举、外平台声明在本机出现均阻断。声明为其他平台的缺失引用报告为 `platform unavailable`，不补入本机快照、不记作通过，也无需维护者在另一系统重跑。

[CI](tooling-delivery.md#ci-与发布) 在同一提交的 Linux 和 Windows 分别从本机枚举核对平台声明和 Case；两端均须通过。快照检查与实际测试执行分别提供证据。
