### Case RESOURCE-EAGLE-WRITE-SESSION-AUTHORIZATION-001: 取消和切库使尚未作答的写授权失效

Tests:
- `test:1115533ae10f1ac3c4ce66ee7decd8a8392079e32d093f06f07c7c698e6c1c8a`
- `test:9956ec1920066826f00dbbabb1b23808d9335bba7698ac7dea69a33eddea83d6`

Tags:
- `resource-records`

Contract:
- 读写授权只适用于发起授权时的会话。主动取消或切库立即撤销尝试，返回原库后也不能重新使用旧授权。

Proves:
- 用受控 Promise 暂缓批准。分别触发主动取消和切库再切回，确认控制器在批准返回前已停止。迟到的批准未进入 `starting` 或 `running`，从未发布写会话。
