### Case RESOURCE-EAGLE-REPLICA-CLI-INTENT-001: CLI 校验固定副本的三种显式操作意图

Tests:
- `test:2796c0a580b8f5ef1335432ea2e14d0a809b7094e8fb07fd2d4e4f70520e6d11`
- `test:afacbc5a2cbcc1b7aab038a394a31a2c68d7964a948ccad8d72236f09cc6bf0b`

Tags:
- `resource-records`

Contract:
- CLI 的提交、确认和展示分别解析。确认与展示互斥，旧固定副本摘要守卫仅用于提交，显式操作遵守固定项绑定与各自前置条件。

Proves:
- 真实 CLI 对三种非法参数组合返回退出码 2 与互斥错误。单独使用 `--confirm` 或 `--display` 进入对应执行路径，在没有未决或已确认快照时以退出码 1 报错，无主 JSON 建立。
- 未绑定固定条目时 `restore` 返回 `index-required`。没有可用写会话的 `sync` 以非零退出，JSON 报告未调用替换、未尝试展示，主 JSON 字节未变且未创建目标库。
