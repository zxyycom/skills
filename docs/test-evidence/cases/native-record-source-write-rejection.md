### Case NATIVE-RECORD-SOURCE-WRITE-REJECTION-001: 显式多源 key 拒绝写入并保留完整现场

Tests:
- `test:40996e6ea3a5a44e73e374393ba8c3044de6a9780f029262df0edcaafab166d3`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 调查写请求的显式 key 展开为多源时须拒绝，不能选首源或回退。

Proves:
- 真实调查 `batch --apply` 的新建请求对多源 key 退出 1，返回 `config-error` 和恰好单源要求；整个私有 fixture 的路径、目录成员和文件字节不变。
