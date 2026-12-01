### Case RESOURCE-EAGLE-EDIT-READBACK-001: Eagle 变更发布可回读

Tests:
- `test:44233fd72ccbe195209c31d4b7d8c27f6a4df4de07840f05ca06c415cb5b9b0c`

Tags:
- `resource-records`

Contract:
- 新适配器读取已提交元数据与关系变更；编辑受管记录不改原对象。

Proves:
- 逐项提交标签与关系增改删，从新 adapter 核对关系角色确实变动及移除，检查原件内容和原生标签不变。
