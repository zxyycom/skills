### Case NATIVE-RECORD-IR-MARKDOWN-001: 调查文档的身份、正文与资源链接

Tests:
- `test:2c23b842ec656021221aab513bd89a18ef11194a607780728ee1420621db589e`
- `test:3e7c8905846baafb02876baf305ecdf8be4085c5a4ac700082d95b1bbb3292f5`
- `test:631231617ba3f42b37e3446d8546e6d93389636e4582f4983997eee4757e4e06`
- `test:aa5d37f9a79672d95216dda84be9a18de18943caab8cd51c0c8e04c6ca65de2f`
- `test:f7f8b51d22df475cc0e2fb366c96317d3ec698c61fdf9cf6c5e7457f3f5e5c24`

Tags:
- `record-rust`

Contract:
- 调查报告须区分身份发现和正式正文校验，守住资源链接及 owner 边界。

Proves:
- 固定报告检验无须完整有效正文即可发现身份、正式来源的 UTC 日期及必需章节、字面括号文件名和越界链接。
- 所有者树需匹配捕获与直接声明；改身份只更新所选 ID 与相应资源链接。
