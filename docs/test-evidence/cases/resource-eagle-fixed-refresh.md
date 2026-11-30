### Case RESOURCE-EAGLE-FIXED-REFRESH-001: 固定 ID 刷新失败保留工作副本

Tests:
- `test:800783d0f39c287720e13643aaa3c69a4383349543f3311ad67312df8c3e9741`

Tags:
- `resource-records`

Contract:
- 当前读取不能退回旧缓存；验真失败不得覆盖已校验副本。

Proves:
- 先生成好缓存，再分别篡改与移除固定索引文件；新适配器报告摘要不符或不可用，缓存字节未变。
