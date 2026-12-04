### Case NATIVE-RECORD-GIT-PREPARE-FAILURE-001: 对象准备失败保持 Git index 原字节

Tests:
- `test:48e1368e1f640b04123b4925fc997eb43489726aaf637987557ec61b94b97fd3`

Tags:
- `record-rust`

Contract:
- 尚未确认对象准备成功时不能更新 index。

Proves:
- 真实私有 Git 仓阻断 loose-object 目录写入，替换操作报失败且 index 与原字节相同。
