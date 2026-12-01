### Case RESOURCE-INDEXED-SHOW-001: 索引发现与详情回读分离

Tests:
- `test:66ce520916c50852f94c78c97e9d157aebfb0ab555030c104f9d3a3b4688ae66`

Tags:
- `resource-records`

Contract:
- 发现按组合筛选与关键词返回确切引用和命中字段；详情要求读取权威源。

Proves:
- 独立标题与文件名探针检查命中依据；匹配关键词且命中一个但不满足全部 tag 时返回空。移除卡片后仍可查索引，按引用详情失败。
