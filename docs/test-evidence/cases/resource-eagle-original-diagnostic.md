### Case RESOURCE-EAGLE-ORIGINAL-DIAGNOSTIC-001: 原件错误诊断有界并剔除凭据

Tests:
- `test:30855ad59e1f6834d876b03976221e607645b00b2c169a964190847042ab12d8`

Tags:
- `resource-records`

Contract:
- CLI 应显示经过筛选的原件错误详情，严格限制诊断正文大小。

Proves:
- 回环 500 回执的阶段、错误码和 Unicode 文件名进入错误详情，裸会话 token、另一个 Bearer 凭据和控制字符均被过滤。解析层拒绝声明 4097 字节的错误正文。
