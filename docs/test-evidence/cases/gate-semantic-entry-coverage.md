### Case GATE-SEMANTIC-ENTRY-COVERAGE-001: 语义 Gate 覆盖公开测试入口

Tests:
- `test:b5bd42bbb59b56de218a9ac674b85871d21d973339df64a210d401cb3101d8bc`

Tags:
- `repository-tooling`

Contract:
- 由语义 Gate 分组执行的公开 Bun、Node 测试应使用对应运行器，完整覆盖各入口的测试文件。

Proves:
- 展开公开聚合入口和 Gate 包装入口，核对两边的运行器与文件清单相同，且 Gate 条目不重复、文件实际存在。直接调用的 package 脚本、显式 ZIP 验收和 MCP Shell 外部集成不属于这次对账。
- 分别选择 Eagle 服务和 ACL 范围时，前者路由到服务测试文件，后者只路由到 ACL 文件；两者都使用 `node --test`。
