### Case RESOURCE-EAGLE-HISTORY-BOUNDARY-001: 日用构建不读取历史指针

Tests:
- `test:da61685ef5404253c72363469a2c0eb063a22115a31d4dd9c9a994acf364abb5`

Tags:
- `resource-records`

Contract:
- 默认构建在未绑定固定索引时不得以历史指针诊断代替日用索引入口。

Proves:
- 未绑定固定索引的初始化检查返回 INDEX_REQUIRED，且不调用任何 Eagle 传输读取。
