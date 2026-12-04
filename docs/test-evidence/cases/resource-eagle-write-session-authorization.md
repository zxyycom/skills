### Case RESOURCE-EAGLE-WRITE-SESSION-AUTHORIZATION-001: 切库使尚未作答的写授权失效

Tests:
- `test:1115533ae10f1ac3c4ce66ee7decd8a8392079e32d093f06f07c7c698e6c1c8a`

Tags:
- `resource-records`

Contract:
- 读写授权只适用于发起授权时的会话，切离该库再切回也不能重新使用旧授权。

Proves:
- 实际控制器等待合成 SDK 的授权弹窗时切库再切回，随后给予批准；控制器从未进入 `starting` 或 `running`，设置也从未发布写会话。
