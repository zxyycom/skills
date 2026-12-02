### Case INVESTIGATION-STAGE-SOURCE-PATH-UPDATE-001: 暂存索引指向的报告而非同 ID 文件名下的其他报告

Tests:
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- domain 按工作区索引 sourcePath 选择报告，不以看似同 ID 的文件名覆盖其他报告。

Proves:
- 真实 domain 依据索引将 alpha 暂存到 add.md；canonical 文件名 240229-alpha.md 实际属于未选 foxtrot，保留其不同的 pending 与工作区字节。
