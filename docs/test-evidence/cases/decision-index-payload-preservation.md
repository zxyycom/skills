### Case DR-INDEX-PAYLOAD-PRESERVATION-001: index scope 保留未选 pending 索引投影

Tests:
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`
- `test:f33c933c17e5acde3da6af37c9c3527783cd4d574dad9ba15d7bc4d4d59a9150`

Tags:
- `decision-records`

Contract:
- index scope 更新所选索引投影并保留未选 pending 投影。

Proves:
- 真实决策 CLI index 步骤只写所选索引项；逻辑合成验证已有的未选 pending 投影及来源版本保持。
