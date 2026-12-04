### Case GATE-INCREMENTAL-ACTIVATION-001: 增量 Gate 按输入身份复用成功收据

Tests:
- `test:2fb76708e510e04e1a0a149e68d43f9fcdb1775401ef0bf2704f9db3be22c00b`
- `test:4cf1481a980a7c9e2b698a960216ccebdb521f7b6ab5bfcec15c04d491d7e914`
- `test:93b68e5f5a76214f2f1e9b51b68fee5846e91f3faaeeaaa4d55b64f71a235288`
- `test:dd79f2cb4055b222db945a10f9b889fa1276ac8b859428482e5fbfb6a4134f58`
- `test:f0f651c00091ab5166b7ab9ad7756d7bcea980ffbc33cc8a13c386c38548350d`

Tags:
- `repository-tooling`

Contract:
- `changed` 以已通过检查的输入、工具和环境身份判断是否复用收据。

Proves:
- 首次计划选中全部受收据管理的检查；再次运行可复用已有成功结果。移除类型检查收据会同时激活类型检查和 lint。格式不兼容的收据会触发重跑。
- 被 Git 忽略的 `.mts` 变更会激活类型检查，夹具内的嵌套依赖也在快照中。同样的工作树内容提交后仍可复用；删除文件或换路径重建会激活相关检查。
- 改变受跟踪的环境变量或 Bun 版本输出会改变指纹，只改 shell 记账变量 `_` 不会。受跟踪的环境变量变化还会使已有收据失效。
