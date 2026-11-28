### Case RESOURCE-BATCH-CONFIRM-LEGACY-001: 旧日志的绑定边界

Tests:
- `test:a10b7e986e2697b0ce48de91e0084e1d1598f7118691d6a39dbdff491ba02b95`
- `test:ef5e2f575cc7313502322015f606c58e5bdf7d971039b303e4f318156cc4ab94`

Tags:
- `resource-records`

Contract:
- 旧 V1 日志的确认须能证明原恢复目录。既无目录身份也无 origin 的日志（含复制件）不得取得确认值；兼容有可核对 origin 且仍在原处的旧日志，不重开登记源。

Proves:
- 比较留在原处与复制的旧日志：两项绑定证据都缺失时只说明不可确认；带可核对 origin 的 V1 仅原处可预览并确认，复制后拒绝，历史回执不会被补造。
