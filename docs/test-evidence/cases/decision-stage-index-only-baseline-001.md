### Case DECISION-STAGE-INDEX-ONLY-BASELINE-001: Stage 从仅派生索引的 revision 基线建立决策

Tests:
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`

Tags:
- `decision-records`

Contract:
- HEAD 只有合法空索引时可暂存新发布对象。

Proves:
- 无首提交的真实 CLI 先 index 暂存所选投影而不写正文，接着 domain 暂存其正文并保持前一步索引字节。
