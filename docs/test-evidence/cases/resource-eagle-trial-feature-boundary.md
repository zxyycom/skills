### Case RESOURCE-EAGLE-TRIAL-FEATURE-001: 旧试验绑定不能启用传输

Tests:
- `test:76cd6f3770c745cbc8fe0a4bb1c2c272389c6e18fabbed7e9181e01c7cea7a88`

Tags:
- `resource-records`

Contract:
- 历史诊断不包含旧试验写传输；存在旧信箱绑定时拒绝，不转入其他传输。

Proves:
- 仅在绑定判断层观察：未配置旧绑定不触发该拒绝，已配置则返回明确的已移除诊断。本节点不启动 CLI，也不观察网络接线。
