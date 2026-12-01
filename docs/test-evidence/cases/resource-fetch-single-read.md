### Case RESOURCE-FETCH-SINGLE-READ-001: 冷取件只读一次原件

Tests:
- `test:56e30fb6b406ff38c64a9bf74b0d16b5a9b9cb7f39aefbcdb0f97d99b92e1fb6`

Tags:
- `resource-records`

Contract:
- 冷取件复制并验真原件，已验证的缓存命中不重开原件。

Proves:
- 计数读端对同一对象先冷后热取件：首次缓存为预期字节，第二次命中，两次合计打开一次且只读三个原件字节。
