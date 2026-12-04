### Case GATE-RELEASE-PACKAGE-ISOLATION-001: 发布包只写独占 staging

Tests:
- `test:1475f7f31d3c59cf8dd7c2525f1f403806fde531a4ff98b82ca77bc603b775b7`

Tags:
- `repository-tooling`

Contract:
- 生产打包入口只使用本轮独占新目录，不清空已有 `dist` 或旧 staging；不安全名称和目标冲突均不得覆盖已有内容。

Proves:
- 在临时目录调用真实分配及打包入口：非法名称在创建 dist 前被拒绝；成功制品位于本轮 staging，已有 dist 文件与旧 staging 字节不变；同名重试被拒绝，首次 ZIP 和同目录哨兵文件字节不变。
- 不观测打包进行中的并发时序，不验证远端发布或跨平台安装。
