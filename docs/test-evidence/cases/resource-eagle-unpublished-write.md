### Case RESOURCE-EAGLE-UNPUBLISHED-WRITE-001: Eagle 对象与索引发布故障

Tests:
- `test:ae467b5b912cadfcd874eced59402c3b0d3a81b168d11e2024be9717cd897087`

Tags:
- `resource-records`

Contract:
- 导入对象不等于已发布。丢失导入回执后，只能据固定索引与对象的读回判断，不自动重新导入。

Proves:
- transport 夹具导入后丢失回执，重开仍读到旧固定索引，读回报告未知和未发布对象的确切 ID；只导入一次，没有替换索引。
