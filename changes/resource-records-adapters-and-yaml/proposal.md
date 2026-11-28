# Proposal

为上游 `resource-records` 的资源查询与 YAML 编辑提供一套 Rust CLI，由 Markdown 和 Eagle 适配器承接存储差异。

## Why

[现有 skill](../../skills/resource-records/SKILL.md) 从 Markdown 卡读取详情、构建索引；Eagle 试用端则从库中取数并写回。两者应共用资源引用、搜索、关系和写入结果的含义，而不是让 Agent 根据存储格式改换工作方式。

## Outcome

同版 skill、帮助和原生 CLI 提供四个日常入口：`show` 列表、筛选、搜索或读详情，`trace` 查关系，`fetch` 取原件，`batch` 处理单项或多项 YAML 编辑。写入报成功后，下次普通查询能读到变更；中断按项报告可核实的状态。接口和适配器边界见[设计](design.md)。
