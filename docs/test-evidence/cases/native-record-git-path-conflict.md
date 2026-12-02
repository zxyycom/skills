### Case NATIVE-RECORD-GIT-PATH-CONFLICT-001: Git 选中路径组件冲突

Tests:
- `test:a9d73fb29bb7c4b904ab0b242c484c6af02ac134d48a452e874a6c0614db0702`
- `test:d044e985be34948beffb2436974bc1754fc2e52f06d4b89b6002186636306be3`

Tags:
- `record-rust`

Contract:
- Git 暂存不得用路径祖先或后代冲突覆盖未选条目，显式选中删除可替换路径。

Proves:
- 纯逻辑验证双向路径组件冲突、显式删除许可和相似文本前缀；一个真实 Git 场景验证未选冲突项不会被驱逐，显式选中删除后同批替换成功。
