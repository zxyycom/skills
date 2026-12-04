### Case INVESTIGATION-RESOURCE-REFERENCE-001: 随附资源链接保留字面括号并拒绝路径穿越

Tests:
- `test:631231617ba3f42b37e3446d8546e6d93389636e4582f4983997eee4757e4e06`

Tags:
- `investigation-report`

Contract:
- Markdown 随附资源链接可使用带成对括号的文件名，但不得穿越资源路径。

Proves:
- 正文解析保留 `240229-report/evidence(1).txt`；指向 `240229-report/../secret` 的链接产生资源错误。
