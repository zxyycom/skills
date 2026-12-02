### Case INVESTIGATION-STAGE-PENDING-MOVE-AGAIN-001: 保留失去索引定位的旧 pending 路径

Tests:
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- domain 使用可信索引或所选 locator 定位旧位置，不认领无可信定位的 pending 路径。

Proves:
- 真实 domain 清除 HEAD 的 old.md 与 pending 索引定位的 staged-old.md，暂存 move.md，并保持没有可信索引定位的 unclaimed.md。
