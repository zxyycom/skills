### Case NATIVE-RECORD-COLLECTOR-001: Cargo 原生测试实体采集

Tests:
- `test:6314a0ef63ea947e8e2a30bec20657177e50841568b085143bac523de54fedad`
- `test:7d64416438952d5100295605b714e508d842084977b12395528475d050836b16`
- `test:ab0432d760d02d372ee9ca9e277a14a7f0a1519c0a261a5045399087bb703717`

Tags:
- `record-rust`

Contract:
- Cargo 采集器按目标和测试名识别实体，包括标记为 `ignored` 的测试；枚举数据必须能解析为有效节点。

Proves:
- 临时 Cargo 包在库和集成测试目标中声明同名测试。采集得到两个独立实体及各自的重跑命令，并保留 `ignored` 节点。
- 输入重复的节点名、无法识别的枚举行或结构错误的 Cargo 元数据和制品消息时，解析器报错。
