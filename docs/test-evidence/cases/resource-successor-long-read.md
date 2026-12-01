### Case RESOURCE-SUCCESSOR-LONG-READ-001: 长沿革按指定版本读取快照

Tests:
- `test:2a5c5ba6fec691becf9deda300d676c0e3a78e455a033780f5af059264a62f65`

Tags:
- `resource-records`

Contract:
- 长沿革的单版详情只呈现请求版，不要求打开其他版本的媒体。

Proves:
- 在 256 版索引中查第 137 版，核对标题、正文、前序和非当前标志；返回一个版本，条目查询只访问固定索引，不证明 CPU 时间复杂度。
