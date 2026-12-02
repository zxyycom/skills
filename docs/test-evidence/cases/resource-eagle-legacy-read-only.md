### Case RESOURCE-EAGLE-LEGACY-READ-ONLY-001: 默认维护不回退旧指针

Tests:
- `test:da61685ef5404253c72363469a2c0eb063a22115a31d4dd9c9a994acf364abb5`

Tags:
- `resource-records`

Contract:
- 默认构建未绑定固定 ID 的维护不读取旧指针，也不能沿旧路径创建指针。

Proves:
- 合成传输未绑定固定 ID 时，维护检查在任何库读取前返回 INDEX_REQUIRED。
