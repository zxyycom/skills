### Case GATE-DEFINITION-CATALOG-001: Gate Definition 声明项目选择与交付前置

Tests:
- `test:7795ed2515d72eb0607c8553ab51afc998def0fc11506549c135f106d3ec43b4`
- `test:920b23dd5536416e9499cd599fbab2aed384d7de3ec2e7cc7adfcd8e04cbcc65`
- `test:a8d354c408963128813e6eb1ddf0464e27f0ef55ee1ac63cb7e1a14226979399`
- `test:b5bd42bbb59b56de218a9ac674b85871d21d973339df64a210d401cb3101d8bc`

Tags:
- `repository-tooling`

Contract:
- quick、selected、changed、full 与 release 使用同一完整 Definition；quick 执行批准的六项必要集，保留完整 catalog、依赖与资源。
- 三个交付 Check 仅在 release 激活，打包必须等完整质量检查和版本授权通过。
- 各命令独立执行并拥有自己的结果。

Proves:
- quick 必要集与独立列出的环境、秘密检测、JSON、JSON schema、Markdown 链接、Markdown lint 六项一致；必要集成员不带工具激活条件，typecheck、lint、format:check、validate 等范围外成员与禁用 flag 做原生 all 相交，所有成员的 dependsOn 与 resourceClaims 不变。
- 对不由 Gate 直接调用的公开 Bun、Node 测试脚本，展开聚合入口后，按运行器和文件与语义 Gate 的实际清单对账；文件存在且条目不重复。显式 ZIP 验收和 MCP Shell 外部集成由各自入口执行，不在对账范围内。
- 三个交付项的 release flag 传播到前置；prepare 依赖环境，version 依赖 Definition 中全部非交付项及 prepare，pack 依赖环境与 version。
- 使用原生 runner 执行 release 图且模拟普通类型检查失败时，prepare 通过，版本授权和打包均为 `unavailable`，未调用打包器。
