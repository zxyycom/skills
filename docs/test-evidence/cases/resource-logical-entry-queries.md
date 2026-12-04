### Case RESOURCE-LOGICAL-ENTRY-QUERIES-001: 逻辑入口可在物理文件出现前登记并回读

Tests:
- `test:e3445e30405e4f291c7952b575a499162901fee3d25b593fe931032df86a3d8a`

Tags:
- `resource-records`

Contract:
- 逻辑入口是记录中的导航信息；其目标无需已经存在，后来创建目标内容不改变索引事实。

Proves:
- 物理入口不存在时实际生成索引，按确切版本回读目录和文档入口；随后创建入口文件和目录内容，索引重建仍无变化。
