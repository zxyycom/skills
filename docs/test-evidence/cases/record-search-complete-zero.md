### Case RECORD-SEARCH-ZERO-001: 共享文件搜索返回完整零命中及生效预算

Tests:
- `test:5a19c30cd50d868072baab139ffa1f33364f69702e9178ca299a771d4939e267`

Tags:
- `record-search`

Contract:
- 无命中时，共享文件搜索应返回精确零计数、完整覆盖和实际读取预算。

Proves:
- 无匹配文件时命中为精确 0、返回 0，扫描、结果和预览均完整；返回实际的文件数量和字节上限，并拒绝无效预览预算。
