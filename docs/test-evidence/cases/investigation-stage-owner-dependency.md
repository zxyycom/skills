### Case INVESTIGATION-STAGE-OWNER-DEPENDENCY-001: all scope 核对未选 owner 的直接引用资源

Tests:
- `test:0acdc48dd7a68389b4b58df1764b091895e11ecad388f9e77a27f3fc278e77a8`
- `test:8d3ddfbea36adc6062b9a1cf3cbce873e7240769b21e7a28b9854c96da7e2305`

Tags:
- `investigation-report`

Contract:
- all scope 暂存消费者及索引时，未选 owner 的直接引用资源须在工作区与 pending 保持同一表示。

Proves:
- 真实 Git 的 all scope 在工作区资源与 pending 内容不一致时拒绝，保留索引原字节；逻辑验证内容、文件模式和合并阶段的匹配条件。
