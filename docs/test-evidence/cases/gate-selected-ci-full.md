### Case GATE-SELECTED-CI-FULL-001: CI 不被显式选组缩窄

Tests:
- `test:93348b9e2d849a0b1440c57f5876b4d3e0652cc4f2c03c9c3e53f193f8ddb4e0`

Tags:
- `repository-tooling`

Contract:
- CI 接收合法 selected 请求后仍执行完整 base；显式能力 flag 与 selectionScopes 不得削弱完整验收。

Proves:
- 模拟 CI 并请求 `gate-tests`，准备器收到 `full`；Definition 和运行控制不带选组过滤。
- 使用原生调度与记录执行 ID 的替身操作，核对所执行 ID 等于完整 base，且准备与发布入口各调用一次。
