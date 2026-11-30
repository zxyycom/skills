### Case RESOURCE-EAGLE-UNPUBLISHED-WRITE-001: Eagle 对象与索引发布故障

Tests:
- `test:3c36bf919197d430394537f8cbede8e89ce45edbd021b7d13746a5becd4f43de`
- `test:ae467b5b912cadfcd874eced59402c3b0d3a81b168d11e2024be9717cd897087`

Tags:
- `resource-records`

Contract:
- 导入对象不等于已发布。旧指针路径的未发布候选不属于当前索引；本 Case 不覆盖固定 ID 替换。

Proves:
- 写后丢导入回执时，重开只能读到旧索引，读回报告 Unknown 和未发布对象 ID，未再导入；旧指针更新前中断时，读回报告 Unknown 和候选父修订，下一次准备拒绝且未创建新候选。
