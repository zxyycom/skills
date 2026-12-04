### Case TEST-EVIDENCE-PROJECT-NODE-REGISTRATION-001: 实体快照收录 Node 目标并保留重跑入口

Tests:
- `test:7d6df3e6c710af0a41c2d432be5342d0b9dceb724c4b87d84f9cf01b5323a53b`
- `test:f01a5121eb2729044f8dff08245c0363275756dc6ca2d463951b6f6a58c9f1a9`

Tags:
- `repository-tooling`

Contract:
- Node 目标参与统一采集，实体的重跑命令保留公开入口的 `node --test`。

Proves:
- 冷启动的项目检查识别 CommonJS 测试。另一份夹具要求在 Bun 中采集 Node 目标；共享源的快照同时保留自己的源位置和 Bun、Node 两个公开入口的重跑命令。
