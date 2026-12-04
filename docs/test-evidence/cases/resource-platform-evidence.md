### Case RESOURCE-PLATFORM-EVIDENCE-001: 按当前平台判定缺失的测试引用

Tests:
- `test:d45274e6e9e2e48642a7ec8316d1f5b556d9236f97a24d92ce649230e46e3019`
- `test:f01a5121eb2729044f8dff08245c0363275756dc6ca2d463951b6f6a58c9f1a9`

Tags:
- `test-evidence`

Contract:
- 只有明确声明为其他平台的缺失节点可以标记为不可用。未知引用、本机应有却缺失的节点和意外出现在本机的外平台节点均须报告。

Proves:
- 使用 Windows、Linux 和未知平台输入，分类器区分外平台不可用、未知引用、本机缺失和外平台节点意外出现。
- 在项目检查入口，有声明的外平台引用随成功结果列为不可用；换成未知引用后得到引用错误。
