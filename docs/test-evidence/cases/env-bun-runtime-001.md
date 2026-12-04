### Case ENV-BUN-RUNTIME-001: 环境复用可运行的 Bun 而不限制版本

Tests:
- `test:53bc57bdb36c9940276283fbf172bcce2dac008582d65c46c29c35ab7d94e448`

Tags:
- `repository-tooling`

Contract:
- 环境入口不要求 manifest 声明 Bun 版本；可运行的 Bun 可以直接复用，不因版本号不同被拒绝或触发替换安装。

Proves:
- 夹具未声明 `engines.bun`，但已有 Bun 1.4.1。`setup` 成功并报告实际版本，工具日志中没有 npm 或 Corepack 调用。
