### Case RESOURCE-EAGLE-MAINTENANCE-PARSE-001: Eagle 旧索引维护只接受检查与预演

Tests:
- `test:a2e2649858911a48e34bb3c51bfb4b11697fbc8fb7b6c94d0df2be5cfde6df10`

Tags:
- `resource-records`

Contract:
- 公共 CLI 的 Eagle `initialize-index` 只检查，`migrate-index` 仅按明确的旧整文件摘要预演；二者不能通过 `--apply` 转为写操作。

Proves:
- 正常绑定参数分别通过解析；在相同输入上仅增加 `--apply`，两条命令均在 maintenance 参数验证阶段拒绝。测试不创建维护试件、不打开 Eagle，不证明维护执行结果。
