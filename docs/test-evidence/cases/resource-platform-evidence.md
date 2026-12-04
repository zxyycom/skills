### Case RESOURCE-PLATFORM-EVIDENCE-001: 平台限定测试引用与本机覆盖

Tests:
- `test:d45274e6e9e2e48642a7ec8316d1f5b556d9236f97a24d92ce649230e46e3019`
- `test:f01a5121eb2729044f8dff08245c0363275756dc6ca2d463951b6f6a58c9f1a9`

Tags:
- `test-evidence`

Contract:
- 项目检查区分平台声明的外平台节点、本平台缺失节点及未知引用；本机实体均须有 Case。
- 缓存只复用同一来源的枚举实体；Case 引用仍在每次运行计算。

Proves:
- 双平台分类分别识别不可用、未知、本机缺失和反常出现；未知平台不豁免缺失引用。
- 首次真实注册报告外平台引用不可用；改 Case 后阻断新添的未知引用，同时注册轨迹未增长。
