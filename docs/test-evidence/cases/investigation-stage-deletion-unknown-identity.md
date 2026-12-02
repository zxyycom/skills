### Case INVESTIGATION-STAGE-DELETION-UNKNOWN-IDENTITY-001: 局部删除不发现未知位置的未同步身份

Tests:
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- domain stage 删除仅处理已知位置，不把未知 W 位置的来源自动纳入 pending。

Proves:
- 真实 Git 中报告身份已从工作区索引删除，已知旧位置不存在，另一个未定位文件却含同一 ID。domain 暂存旧路径删除，保留未定位文件的工作区字节且不暂存它。
