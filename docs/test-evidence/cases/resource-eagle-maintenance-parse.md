### Case RESOURCE-EAGLE-MAINTENANCE-PARSE-001: Eagle 旧索引维护只接受检查与预演

Tests:
- `test:a2e2649858911a48e34bb3c51bfb4b11697fbc8fb7b6c94d0df2be5cfde6df10`

Tags:
- `resource-records`

Contract:
- 公共 CLI 的 Eagle `initialize-index` 只检查，`migrate-index` 仅按明确的旧整文件摘要预演；二者不能通过 `--apply` 转为写操作。

Proves:
- 两条只读命令在正常参数下通过解析；只增添 `--apply` 便在参数验证阶段拒绝。本节点不调用维护执行器，也不证明迁移预演的输出或旧信箱绑定行为。
