### Case GATE-INCREMENTAL-ACTIVATION-001: 项目增量 Gate 只省略输入闭合且精确命中成功证明的 Check

Tests:
- `test:0e6174025a63b00d62e9817747cf354e3e563f656eb00d11b517d025e329ff68`
- `test:4576387f82bd117c6c48a19b7333fd21c998cd404b83041740624f24b0930aca`
- `test:4cf1481a980a7c9e2b698a960216ccebdb521f7b6ab5bfcec15c04d491d7e914`
- `test:5b0ddc62633a4d952de6dc4fe902b64d3eea0ffe89220a3b7cf88286b944d1e4`
- `test:5d54646d5e0fb8e28461dd0f04f9c3dc45606d0604364af5a35abf99a0249ac0`
- `test:609ca3e91f4ca884938567a13296abcada4e1ebdaf40ad4aef69ca543252d097`
- `test:6ab9df7c2a90fd876d134cca161d161f555bc9ff40bb0ebff31dc8311f21d41e`
- `test:6f5d366897a26ff4053346848ac02d30cd303b4b26c1214abcd96261ec1880a2`
- `test:d825378f472ef53ac559c333ac43315d190105fe505b3cf2d065eb83b8566b11`
- `test:dd79f2cb4055b222db945a10f9b889fa1276ac8b859428482e5fbfb6a4134f58`
- `test:e9c31928ab6887c81bde7172119ea4ec63857a995d16df071fe1c20dff4ca57f`
- `test:f0f651c00091ab5166b7ab9ad7756d7bcea980ffbc33cc8a13c386c38548350d`
- `test:f3c7e9fa7c0844ac9424ae52276364b6b0232c8d7279000d68db7beaee7a2a70`
- `test:f6a6b1afb19b36c558e1976ae1955a6a1f536cce46d6cfae035317d70cb49133`

Tags:
- `repository-tooling`

Contract:
- changed 为维护脚本、语义测试和 Markdown 内容检查维护输入成功 receipt；环境及其余原生材料每轮执行。只有声明输入闭合、工具与环境身份精确、所选命令通过、最终 Run 成功且起止快照一致时才发布证明；release 全量执行，原生依赖负责激活前置。

Proves:
- 首次计划选择全部受 receipt 管理的检查，持有成功 receipt 且输入稳定时可复用；单项 receipt 缺失激活相关工具订阅者或必要生成前置。发布器拒绝失败的 Run 或缺少所选检查通过状态的结果。
- Git 与磁盘快照纳入代表性的 ignored fixture、`.mts` 与测试 fixture 内的 `node_modules`；源码从 dirty 变为相同内容的 clean 状态可复用，删除或另路径重建时判定执行相关检查。
- 未知路径或符号链接导致输入闭包不完整时不得发布；越界或非 UTF-8 路径、预算超限或采集失败触发保守回退。
- 工具或环境身份改变使证明失效；shell 记账变量不改变身份。非仓库计划选择全部受 receipt 管理的检查；release 计划选择完整 catalog，不采集或发布证明。
- 损坏的 receipt manifest 不得用于复用；不可写 cache、结束采集失败或起止漂移均不得发布成功证明。
