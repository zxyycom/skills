### Case RESOURCE-PLATFORM-EVIDENCE-001: 平台限定测试引用与本机覆盖

Tests:
- `test:053432875dec1481e93c3639bb52b4b1c355b7041a7c2d45bec65d856df65281`
- `test:3398979ce653c672574e66a2631bac4cc24caaf01edcc8894cda624d3ad13d76`
- `test:bce6d2101432f2d50f3562169b5dc1db688ab423633166b83854fcf044f422a5`
- `test:d45274e6e9e2e48642a7ec8316d1f5b556d9236f97a24d92ce649230e46e3019`

Tags:
- `test-evidence`

Contract:
- 项目检查区分平台声明的外平台节点、本平台缺失节点及未知引用；本机实体均须有 Case。
- 缓存只复用同一来源的枚举实体；Case 引用仍在每次运行计算。

Proves:
- 双平台分类分别识别不可用、未知、本机缺失和反常出现；未知平台不豁免缺失引用。
- 首次真实注册报告外平台引用不可用；改 Case 后阻断新添的未知引用，同时注册轨迹未增长。
- 实际平台声明中的 locator 与固定 Cargo 实体匹配时通过；本机已出现的节点误标为外平台、声明为本机的节点缺失均阻断。
- 用完整缓存清单检查时，在首次读取后修改被 Git 忽略的 Cargo 源文件，最终来源比较以 `project.source-drift` 阻断。
