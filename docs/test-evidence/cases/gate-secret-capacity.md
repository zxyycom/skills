### Case GATE-SECRET-CAPACITY-001: 密钥检测覆盖源码、Git hook 和根配置

Tests:
- `test:93bfe05d0c458250e80522457d64600cdee6f02a5ca4e2ddf74d93faee29223f`

Tags:
- `repository-tooling`

Contract:
- 项目密钥检测同时读取维护源码、Git hook 和仓库根配置。

Proves:
- 在只包含这三类文件的私有目录中运行原生检查，检查通过且报告已扫描三个文件。
