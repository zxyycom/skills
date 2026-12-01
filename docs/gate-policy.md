# Gate 项目运行与质量政策

本文承接性能预算、输入证明、调度与原生材料的精确政策。先以[项目验证模型](validation-model.md)理解证明责任，再从[Gate 执行](gate-execution.md#权威-vibe-门禁)选择范围；运行结果与输入诊断见[运行结果与诊断](gate-runtime.md)。

## 性能报告与快速预算

每轮报告总墙钟和本轮实际执行 Check 的耗时统计。quick 必须同时满足 total < 30s、P90 < 10s、mean < 5s；任一达到或超过阈值即失败。selected、changed、full、CI 与 release 只报告，不设硬预算；显式追加领域检查不借用 quick 的速度承诺。

总墙钟使用单调时钟，从 `runVibeCheck` 入口、输入采集前开始，覆盖业务收尾（含 changed receipt 发布），在性能报告前采样。quick 初判通过时，在报告后末次采样；若此时达到总墙钟阈值，仅补写一次失败报告，不循环。末次采样后的打印、最终报告落盘和 return，以及函数前模块加载、父 Bun 启动均不计入；这不是强制超时终止承诺。

Check 样本只取原生本轮实际 execution/settlement 时长：null、未执行和 receipt 复用项不补零，实际 0 保留；nearest-rank P90 为升序样本第 `ceil(0.9*n)` 项。无样本或非法测量如实报告，并使 quick 失败。

性能政策补充 CLI 成功条件，不改写原生质量 aggregate。项目附加性能 summary 写入不可用时，quick 失败；其余范围明确 warning，不改变原生质量结论或 changed 的 receipt 成功事务。quick 不调用 receipt publisher，预算失败或报告后超限均不会新增通过证明。

## 项目输入与成功证明

只有自动 changed 采集全工作区输入并读取、复用和发布 receipt。quick/selected 不进入此流程，也不删除已有证明；full/CI/release 全执行，不采集或复用。receipt 只证明某项 Check 在完整有效输入下曾通过，不按 branch、HEAD 或目录时间推断。changed 的事务是“输入声明 → 内容与环境身份 → 精确 passed 记录 → 最终成功且无漂移发布”：

1. 可复用 Check 必须声明完整实际输入，包括源码、测试、生成物、配置及其传递依赖，并绑定相关工具链与环境；声明与修改方法见 [Check 编写契约](gate-check-authoring.md#项目输入证明)。采集还覆盖实际读取的 ignored 材料及目录身份。
2. 未知路径、未归属领域文件、symlink、不支持的文件类型、读取错误、采集超限或必要工具探测失败使证明不闭合：在 changed 的有效范围保守执行，不发布部分证明。此回退不参与 quick/selected，也不扩大显式选择。采集上限和诊断见[运行结果与诊断](gate-runtime.md#输入证明诊断)。领域归属检查不能代替 import 和动态读取的依赖审查。根依赖以受信 frozen-lock 安装为前提；包管理器外改写依赖后先修复安装。
3. 只有完整 Check 指纹及订阅能力指纹精确匹配的 passed 记录可复用。缺失、损坏或变化扩大执行；工具链、环境与契约版本变化也影响身份。敏感环境原值不写入证明。
4. 只有 changed 的最终 Run completed/passed，且本次所有实际执行项（包括共享输入和成功前置带入项）均 passed，才重新采集同一输入域；workspace 与工具链指纹无漂移后，原子发布本次通过和精确复用的证明。失败、取消、输出错误、输入未闭合、漂移、采集或写入失败均不发布；起止漂移只阻止发布，不额外改变本次 Gate 结算。cache 不可用只扩大执行，不改变质量结论。

性能 history 只影响调度偏好，原生计算缓存仍按当前材料与规则结算；二者均不是成功 receipt。取舍见[显式本地验证范围决策](decisions/261027-prefer-explicit-local-gate-scopes.md)。

## 调度与命令执行

Gate 最多并行 4 项，外部进程容量为 3、仓库扫描容量为 2。`script:test:check` 和 `test:record-rust:cargo` 各占全部 3 个外部进程名额；Test Evidence 的 `case-runtime`、`project-snapshot`、`project-reference-check` 各占 2 个，三者不互相并跑，但可与占 1 个名额的检查并跑。这些配额不新增成功前置。release CPU 容量为 4，版本管理测试独占全部 CPU 容量。资源从准入持有到结算，性能 history 不能越过硬约束。history 缺失或不可用不改变质量结论，无依赖 Check 即使已有其他失败仍独立结算；release CPU 隔离见[独立资源边界决策](decisions/retain-release-version-control-isolation.md)。

每个命令 Check 从项目根以独立 argv 和继承环境运行，保留完整 transcript。环境命令超时 30s、stdout/stderr 各限 1 MiB；其余命令 stdout/stderr 各限 16 MiB，默认超时 120s。独占外部进程容量的两个完整套件各有期限：`script:test:check` 为 240s，`test:record-rust:cargo`（`--all-targets -- --include-ignored`）为 360s。非零退出失败，无法启动、超时、取消或捕获不完整按 unavailable 结算。失败提示给出重跑命令和 transcript 路径；原始输出不嵌入 machine data。

## 原生材料范围与质量政策

八项原生 Check 的项目配置由 `checks/native.ts` 维护，全部维护材料 selection 共用项目文件政策。上游固定默认排除中的 `**/build/**` 会排除本仓库真正的 `scripts/build/` 构建适配源码，且后置正 pattern 无法穿透该默认层。因此项目显式设置 `useDefaultExcludes: false`，在 selection 中重建上游完整默认排除，只豁免根 `scripts/build/` 这一维护目录；其内材料仍须满足各 Check 的扩展名、角色与业务排除规则。这不是全局允许 build 或生成物参与扫描。

项目政策继续排除上游默认覆盖的 VCS/产品状态、依赖、缓存、覆盖率、日志、临时目录、虚拟环境、构建/生成产物和 `*.generated.*`。其中 build 例外必须有精确边界：根 `build/`、`tools/**/build/`、`scripts/` 其他位置的嵌套 `build/`，以及 `scripts/build/` 内再嵌套的 `build/` 仍被排除；`scripts/build/` 内的 `node_modules/`、`.log/`、`dist/`、`generated/` 等也不能借此进入范围。依赖升级或适配变化时对照上游完整默认集合验收，不能只重建当前想到的少数目录。代码、重复、密钥、JSON、Schema、Markdown 链接与 Markdown 内容 selection 使用同一保护；保留各自既有阈值、规则和历史材料边界。

维护代码是该政策下磁盘中 `scripts/` 的 JavaScript/TypeScript 与 `tools/` 的 JavaScript/TypeScript/Rust，包括 `scripts/build/` 的真实维护源码：selected 的文件/函数指标只使用所选 `kind: code` 领域 `files` 的维护代码投影，quick 不选择代码指标；changed、full、CI 和 release 使用完整维护代码范围，同样不得漏掉构建适配源码。领域文件声明及投影由[编写契约](gate-check-authoring.md#领域范围与检查订阅)维护，不另建指标路径表。投影必须保留原 selection 的 `useDefaultExcludes` 值及完整项目排除，不能只复制 patterns 而让上游默认层重新隐藏构建源码。各领域分别应用自身包含与排除，再将结果取并集；一个领域的排除不能抵消另一个领域的包含。领域 `additionalInputs`、共同配置及共享输入只影响真实检查输入闭包，不自动扩大指标领域。

其余原生材料范围不随显式领域收窄。`docs/investigations/_resources/**` 作为非当前维护材料排除。JSON 与 Markdown 链接显式选择 JSON/Markdown 扩展名，并同时排除调查 `_candidate.*` 作者工作台；格式判断由对应原生 Check 完成。

| 检查 | 当前范围与结算 |
| --- | --- |
| 重复检测 | 保持 `repository-code` 订阅与完整维护代码范围，不因显式选择任意代码领域自动启动或裁剪，保留跨领域比较责任；不少于 150 tokens 的重复片段形成 blocking finding。`tools/skill-updater/tests/fixtures/frozen-native-consumer-925de860/tools/` 是为兼容性测试逐字保留的历史消费者，不参与重复比较；当前消费者、测试及其他 fixture 仍参与。原生 fragments cache 位于 `.log/vibe-check/cache/duplicate-fragments/`，本次仍按当前配置结算。 |
| 密钥检测 | 维护文本型扩展名、Git 属性/忽略文件与 hooks；8,192 文件、单文件 1 MiB、64 MiB 总量上限，高置信 PEM private-key finding、coverage gap 或 unavailable 阻断。 |
| JSON / Schema | JSON 检查维护材料；Schema 显式选择 Task Graph/Test Evidence 的两项 schema 和两项 binding，以配置为 schema 身份，使用 offline registry/catalog。 |
| Markdown 链接 | 当前维护材料的直接 target、anchor、目录和 symlink 由本次验证承担；root-external 使用 report 边界。有限预算覆盖完整维护范围：单文件 1 MiB、10,000 个语义 occurrence、4,096 次直接端点逻辑校验（含 memo 命中，不是唯一 target 数）。parse-facts cache 位于 `.log/vibe-check/cache/markdown-parse-facts/`，命中仍重新验证目标并结算。 |
| Markdown 内容 | `**/*.[mM][dD]` 与 `**/*.[mM][aA][rR][kK][dD][oO][wW][nN]`，另排除调查资源、调查 `_candidate.*`、`skills/**/references/upstream/**` 和 `skills/**/reference-original.md`。blocking 六规则：`no-reversed-links`、`no-missing-space-atx`、`no-empty-links`、`no-alt-text`、`reference-links-images`、`table-column-count`；仅自动 changed 完整输入精确命中成功 receipt 时可省略；执行时可复用 `.log/vibe-check/cache/markdown-lint-facts/` 的逐文件计算事实，仍按完整当前范围和规则结算。链接/锚点由独立 Check 每轮验证。 |
| 文件/函数指标 | 按本节所述执行范围选择维护代码，全部使用 blocking policy。文件指标使用 PATH SCC 4.0.0，函数指标使用随包对应语言 analyzer；finding 进入本次 `machine/records.ndjson`。 |

重复检测对记录 CLI 两域 `QueryResult` 唯一已审阅片段使用原生精确 finding waiver：仅匹配 `tools/record-cli/src/queries/decision.rs:88-112` 与 `tools/record-cli/src/queries/investigation.rs:55-79` 的完整位置组合；保留 Finding 与理由，不降低其他片段阈值。位置变化须重新审阅并更新；此 identity 不包含内容 hash，`unused` 或 `overmatched` 只产生审计记录与 warning，维护者须主动复核，不能视为自动阻断或内容未变的证明。保留独立领域载荷的理由见[决策记录](decisions/261106-retain-domain-query-result-types.md)。

函数普通上限依次为 NLOC、CCN、nesting depth、参数数：产品源码 `45/10/5/5`，自动化脚本 `80/16/8/7`，测试 `100/20/10/8`。低复杂度 NLOC allowance 分别为 CCN 严格低于 `5/7/8` 时允许到 `120/220/250`。每条阻断信号都须验收前处置，仍按[编码规范](coding-style.md#6-保持局部可推理并按责任组织代码)复核真实责任，不以放宽阈值或批量 waiver 替代整改。finding 数量与耗时是测量，不是固定 catalog 边界。
