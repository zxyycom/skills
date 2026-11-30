### Case RESOURCE-EAGLE-FIXED-TRIAL-SEED-001: 隔离固定索引种子

Tests:
- `test:beee53926b4c994f8c03d856c92247eec97a712c49cd87f9d2657d5ef2ad0af8`

Tags:
- `resource-records`

Contract:
- 试验初始化须显式执行，并保留已有旧条目，不以发布指针作为固定 ID 入口。

Proves:
- 非空 transport 夹具中预演不导入；应用仅新增一个种子，绑定返回 ID 后读到空索引及同摘要，旧条目与字节保留，无更新、替换或遗留 bootstrap guard。
