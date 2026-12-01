### Case RESOURCE-SUCCESSOR-PLAN-BOUNDARY-001: 单项计划不授权其他写入

Tests:
- `test:a6c51577474187b1c0dd4ab6ddc3f3c8bf1c42c7cd58485962180bd6ad53dde5`

Tags:
- `resource-records`

Contract:
- 确切订正不能用重试标志放行错误摘要，新操作不能夹在有可写前缀的多项计划里。

Proves:
- 使用错误摘要时适配器只准备不提交；新旧操作混合请求在解析时拒绝，为旧多项请求附加单项摘要也不进入提交。
