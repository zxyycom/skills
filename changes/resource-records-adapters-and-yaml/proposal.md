# Proposal

为上游 `resource-records` 的资源查询与 YAML 编辑提供一套 Rust CLI，由 Markdown 和 Eagle 适配器承接存储差异。

## Why

[现有 skill](../../skills/resource-records/SKILL.md) 从 Markdown 卡读取详情、构建索引；Eagle 试用端则从库中取数并写回。两者应共用资源引用、搜索、关系和写入结果的含义，而不是让 Agent 根据存储格式改换工作方式。

## Outcome

同版 skill、帮助和原生 CLI 提供四个日常入口：`show` 列表、筛选、搜索或读详情，`trace` 查关系，`fetch` 取原件，`batch` 处理单项或多项 YAML 编辑。写入报成功后，下次普通查询能读到变更；中断按项报告可核实的状态。接口和适配器边界见[设计](design.md)。

## Scope

### Intended Change

改造资源角色的原生程序、两种适配器、随包指引与示例，复用现有的 Markdown 记录和 Eagle 资源库。接入项目自己绑定运行时，不改变调查和决策角色的操作。

### Resulting Impacts

区分读取当前索引、按需取原件和显式发布索引的权限。适配器无法无损表示的请求，要在整批第一项写入之前指出；旧调用者由使用项目固定旧版本。

## Success Criteria

1. 相同修订的查询能按标题或原文件名说明命中，按类型双向追溯，并验证确切版本原件；读取当前索引的工作量不随历史长度线性增长。
2. 静态预检不写库；应用后由新进程查到已登记的变更；旧值冲突、回执丢失或索引未发布时按项报告可核实结果，不盲重试。
3. Markdown 编辑保留不相干的字段、人工正文和选用；从随包指引可以调用同版 Windows 候选程序的四个日常入口。

## Affected Owners

[资源 skill](../../skills/resource-records/SKILL.md)负责使用指引，[Record CLI](../../tools/record-cli/README.md)负责实现与构建；项目集成及真实库切换不在此仓操作。
