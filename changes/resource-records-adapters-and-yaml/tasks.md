# Tasks

从 1.5–1.7 并行开发。2.4 只控制 Eagle 无指针写入的启用；以同一构建完成其余验证后交付。1.1–1.4 和 2.1 记录冻结候选的已验能力。

## Readiness

- [x] 0.1 开工文档审计：已按[设计](design.md)及[适配器判据](resources/current-index-and-batch.md)走查查询、取件、批次中断和替换失败；区分两种适配器职责、已验基线与启用条件。

## Implementation

- [x] 1.1 实现索引查询、明确命中依据、类型与方向追溯、按确切引用验真取件；覆盖逻辑条目与多文件版本。
- [x] 1.2 实现 Eagle 当前索引定位、指纹与身份校验、工作副本替换、受控发布与对象回读；旧库的首次准备与日常查询分开。
- [x] 1.3 实现 YAML 静态预检、能力与引用检查、逐项写入及中断对账；Markdown 按无损能力更新卡片和索引。
- [x] 1.4 同步资源 skill、命令契约、示例与构建身份，用公开入口验证[同版冻结候选](resources/windows-candidate-evidence.md)；保留其他角色的行为。
- [x] 1.5 Eagle 适配器改为固定 ID 读取、校验并刷新查询副本；完整索引写回同 ID 并按目标摘要回读。处理刷新失败、旧值冲突及旧候选遗留；保持单写边界。 见[本轮离线验收](resources/offline-verification-evidence.md#固定索引与启用边界)。
- [x] 1.6 简化 YAML 中断和登记：按当前索引查重、按导入 ID 验真，正常路径不扫描全部备注。逐项返回结果，后续写入不依赖恢复日志、人工确认或解锁。 见[本轮离线验收](resources/offline-verification-evidence.md#批次登记和引用)。
- [x] 1.7 统一查询、取件和 YAML 的引用；入库复用验真暂存，冷取件一次复制并计算摘要。Markdown 标签写入用同轮卡片与索引回读。同步四个命令的指引与示例。 见[同版候选验证](resources/offline-verification-evidence.md#17-同版候选验证)。

## Verification

- [x] 2.1 [冻结候选的查询与取件](resources/windows-candidate-evidence.md#21-查询与取件)已分层核验；命中字段、历史长度对照、错误指纹和缓存保护结果见证据。
- [x] 2.2 [最终配对实测](resources/fixed-index-trial.md#最终-windows-配对正常写入与失败刷新)验证静态预检、普通登记标签及增删关系的新进程回读，部分成功与独立后续批次结果明确。回执丢失、未知后无关请求不补日志及不重放，以[原生故障用例](../../tools/record-cli/src/resource_records/eagle/tests/reconcile.rs)验证；已独立复核。
- [x] 2.3 [Windows 正式门禁](resources/offline-verification-evidence.md#编码规范正式-gate)中资源 Rust 与门禁测试两组选组通过；独立复核覆盖主要实现、测试设计和提速前后的用例与结果。
- [x] 2.4 [最终普通 CLI 与插件](resources/fixed-index-trial.md)已在获准隔离库按固定 ID 换版并独立回读；刷新失败保留原缓存。SDK 缺源保旧按该页单列的历史试验验收，未在最终包重放。
- [x] 2.5 验 Eagle 普通登记不遍历无关备注；取件和对应 YAML 字段可直接消费查询返回的确切引用。冷取件只读取一次原件，摘要不符则保留已有缓存。Markdown 卡片与索引不一致时报告失败，保留人工内容。 见[本轮离线验收](resources/offline-verification-evidence.md#批次登记和引用)。
