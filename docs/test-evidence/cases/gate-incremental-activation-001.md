### Case GATE-INCREMENTAL-ACTIVATION-001: 项目增量 Gate 只省略输入闭合且精确命中成功证明的 Check

Tests:
- `test:0e6174025a63b00d62e9817747cf354e3e563f656eb00d11b517d025e329ff68`
- `test:2fb76708e510e04e1a0a149e68d43f9fcdb1775401ef0bf2704f9db3be22c00b`
- `test:4576387f82bd117c6c48a19b7333fd21c998cd404b83041740624f24b0930aca`
- `test:4cf1481a980a7c9e2b698a960216ccebdb521f7b6ab5bfcec15c04d491d7e914`
- `test:5b0ddc62633a4d952de6dc4fe902b64d3eea0ffe89220a3b7cf88286b944d1e4`
- `test:5d54646d5e0fb8e28461dd0f04f9c3dc45606d0604364af5a35abf99a0249ac0`
- `test:6ab9df7c2a90fd876d134cca161d161f555bc9ff40bb0ebff31dc8311f21d41e`
- `test:7b95c67a845a779a534d4469a5ce1586d1f2a9c6a240dc09a39e6a7ed64e8207`
- `test:93b68e5f5a76214f2f1e9b51b68fee5846e91f3faaeeaaa4d55b64f71a235288`
- `test:dd79f2cb4055b222db945a10f9b889fa1276ac8b859428482e5fbfb6a4134f58`
- `test:e27d8dea28b7eb4e361e79e2c315cac72ce5059f16192e4390c91035bb2182fc`
- `test:f0f651c00091ab5166b7ab9ad7756d7bcea980ffbc33cc8a13c386c38548350d`
- `test:f3c7e9fa7c0844ac9424ae52276364b6b0232c8d7279000d68db7beaee7a2a70`

Tags:
- `repository-tooling`

Contract:
- changed 为维护脚本、语义测试和 Markdown 内容检查维护输入成功 receipt；环境及其余原生材料每轮执行。只有声明输入闭合、工具与环境身份精确、所选命令通过、最终 Run 成功且起止快照一致时才发布证明；release 全量执行，原生依赖负责激活前置。

Proves:
- 首次计划选择全部受 receipt 管理的检查，持有成功 receipt 且输入稳定时可复用；单项 receipt 缺失激活相关工具订阅者或必要生成前置。发布器拒绝失败的 Run 或缺少所选检查通过状态的结果。
- Git 与磁盘快照纳入代表性的被忽略 `.mts` 和 fixture 内的 `node_modules`；该 `.mts` 改变后判定执行类型检查。源码从 dirty 变为相同内容的 clean 状态可复用，删除或换路径重建时判定执行相关检查。
- 未知路径或符号链接导致输入闭包不完整时不得发布；越界或非 UTF-8 路径、预算超限或采集失败触发保守回退。
- 环境变量或 Bun 版本探测输出改变指纹，仅改 shell 记账变量不改变指纹；代表性环境变化使既有成功证明失效。非仓库或必要工具探测失败时，计划选择全部受 receipt 管理的检查。
- 不兼容的 receipt 格式不能用于复用；结束采集失败和缓存路径被普通文件占用时返回不同发布失败原因。
