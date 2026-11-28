### Case RESOURCE-MARKDOWN-INDEX-INTERRUPTION-001: 区分卡片写入与索引发布

Tests:
- `test:71ea77a2dfec012d2663fd1822de85c875fe38f1048d2d7f9b510996a2be6adb`

Tags:
- `resource-records`

Contract:
- 卡片已写但索引仍旧不能报告已应用，也不能直接覆盖继续写。

Proves:
- 构造新卡旧索引并重开，验证读回 Unknown 带两项独立证据；再次应用诊断索引陈旧，保留现场。
