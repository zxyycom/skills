# Proposal

为上游 `resource-records` 的资源查询与 YAML 编辑提供一套 Rust CLI，由 Markdown 和 Eagle 适配器承接存储差异。

## Why

Markdown 以资源卡为依据，Eagle 以库内索引和原件为依据。Agent 需要在两种存储上使用同一套查询、关系、确切引用和逐项写入结果。

## Outcome

同版 skill、帮助和原生 CLI 提供四个日常入口：`show` 列表、筛选、搜索或读详情，`trace` 查关系，`fetch` 取原件，`batch` 处理单项或多项 YAML 编辑。写入报成功后，下次普通查询能读到变更；中断按项报告可核实的状态。接口和适配器边界见[设计](design.md)。

## Scope

### Intended Change

改造资源角色的原生程序、Markdown 与 Eagle 适配器、随包指引和示例。调查和决策角色沿用各自的命令。

### Resulting Impacts

日常读取按适配器使用索引，取件写入验真缓存。YAML 请求若含适配器已知无法无损执行的操作，整批在首次写入前拒绝。

## Success Criteria

1. 在同一份索引上按标题或原文件名解释命中、按关系类型双向追溯；取件验证确切版本的原件。Eagle 日常查询只取当前索引，不遍历历史索引条目。
2. 静态预检不写库。Eagle 写入报成功后，新进程从同一固定 ID 的索引查到变更。批次中断按项报告结果；后续独立请求重新核对当前状态即可执行。
3. Markdown 编辑保留不相干的字段、人工正文和选用；从随包指引可以调用同版 Windows 候选程序的四个日常入口。
4. 查询返回的确切文件引用可直接交给取件命令或接受该类引用的 YAML 字段。Eagle 普通登记按索引查重；首次取件在一次复制中校验原件。

## Affected Owners

[资源 skill](../../skills/resource-records/SKILL.md)负责使用指引，[Record CLI](../../tools/record-cli/README.md)负责实现与构建；项目集成及真实库切换不在此仓操作。
