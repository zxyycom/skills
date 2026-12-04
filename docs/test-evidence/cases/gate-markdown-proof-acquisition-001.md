### Case GATE-MARKDOWN-PROOF-ACQUISITION-001: Markdown 内容证明跟踪磁盘选集及其内容

Tests:
- `test:7c98b123fbab6ab2bd71ac48433926ec238b6a8d093ea8438e0eeaf94f3b4faa`

Tags:
- `repository-tooling`

Contract:
- 内容证明跟踪原生选集及其字节，不能漏掉 Git 忽略或使用混合大小写后缀的 Markdown 源。

Proves:
- 新增根目录 `.MD` 与忽略目录下的 `.mArKdOwN` 文件后，二者进入快照且不落入未知归属；计划选择 lint，发布 receipt 后稳定输入可复用。
- 忽略源同长度编辑以及改为 `.txt` 从选集移出，均使计划再次选择 lint。
