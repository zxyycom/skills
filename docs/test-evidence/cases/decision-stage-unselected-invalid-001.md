### Case DECISION-STAGE-UNSELECTED-INVALID-001: Stage 隔离未选择的无效来源

Tests:
- `test:01b3816ffcec8cbbf786bd24060a09f08bd40823da097a002acf3647b3f89563`

Tags:
- `decision-records`

Contract:
- 未选择的非法工作区来源不阻断按发布投影定位的 stage。

Proves:
- 真实 all stage 遇到未选 invalid.md 的非法正文仍成功，该文件不进入 pending 且仍保留原工作区字节。
