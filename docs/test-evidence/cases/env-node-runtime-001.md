### Case ENV-NODE-RUNTIME-001: 环境要求 Vibe 的最低 Node 运行时

Tests:
- `test:9621b7b9868d295383ed59507f96058278696518b124002ded7021b6d6e9244b`

Tags:
- `repository-tooling`

Contract:
- 根 `engines.node` 必须覆盖锁定 Vibe Check 的最低 Node 宿主；环境入口从该边界诊断 Node，不能将不兼容版本报告为 ready。

Proves:
- 给 Gate 环境入口提供 Node 24.17.0，命令退出 1，输出标记 `outdated` 并指出最低版本为 24.18.0。
