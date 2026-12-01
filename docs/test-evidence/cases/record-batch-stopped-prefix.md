### Case RECORD-BATCH-STOPPED-PREFIX-001: 应用失败保留已完成前缀并停止后项

Tests:
- `test:39f57a723606316c903e8d9ca26888e76a50e35ee4d36a00f7cef8affcc8d236`

Tags:
- `record-rust`

Contract:
- 领域错误时停止批次但不回滚已完成项；JSON 按输入顺序报告已完成、失败及未执行。

Proves:
- 两域真实 batch 的第二项可选中刚由第一项新建的候选；第三项继续使用已更名的旧 selector 时退出 1，第四项未执行。
- version 2 的 batch envelope 按顺序保留新建、更名、失败及未执行结果；只有更名后的候选存在，没有生成发布索引。
