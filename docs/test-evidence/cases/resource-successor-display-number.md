### Case RESOURCE-SUCCESSOR-DISPLAY-NUMBER-001: 标题已正确的旧卡只校正编号展示

Tests:
- `test:ff243d7eb47de27a8ad3efbb95a073994e26fc0aca2d5bd601c6f4d4f8187d36`

Tags:
- `resource-records`

Contract:
- 索引标题已正确但卡仍显示资源编号时，允许同值订正；手工漂移不能被覆盖。

Proves:
- 预览点名原卡、编号和目标标题；改名后应用被拒且不替换索引，恢复编号再应用后只剩一版、无导入，登记键、旧资料基线和原件字节保留。
