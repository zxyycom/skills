### Case TEST-EVIDENCE-PROJECT-NODE-REGISTRATION-001: 项目生产器通过 Bun 注册 Node 目标且保留 selector

Tests:
- `test:7d6df3e6c710af0a41c2d432be5342d0b9dceb724c4b87d84f9cf01b5323a53b`
- `test:f01a5121eb2729044f8dff08245c0363275756dc6ca2d463951b6f6a58c9f1a9`

Tags:
- `repository-tooling`

Contract:
- Node 目标原生文件必须经 Bun 注册采集，而实体 selector 仍保持 node --test。

Proves:
- 项目检查在冷启动时识别 CommonJS 测试。另一个 Bun 与 Node 共用测试源的快照同时保留该实体的源位置和完整 `node --test` 定位符。
