### Case GATE-INCOMPLETE-INPUTS-001: 无法确认增量输入时不复用旧结果

Tests:
- `test:0e6174025a63b00d62e9817747cf354e3e563f656eb00d11b517d025e329ff68`
- `test:5b0ddc62633a4d952de6dc4fe902b64d3eea0ffe89220a3b7cf88286b944d1e4`
- `test:6ab9df7c2a90fd876d134cca161d161f555bc9ff40bb0ebff31dc8311f21d41e`
- `test:7b95c67a845a779a534d4469a5ce1586d1f2a9c6a240dc09a39e6a7ed64e8207`
- `test:f3c7e9fa7c0844ac9424ae52276364b6b0232c8d7279000d68db7beaee7a2a70`

Tags:
- `repository-tooling`

Contract:
- 增量计划只对来源和归属完整的输入使用收据。采集失败与已发现但归属不明的输入分别报告。

Proves:
- 非 Git 工作区、工具探测失败、越界或非 UTF-8 的路径会触发回退；文件数和字节数超限分别产生对应诊断。
- 未归属的文件和输入中的符号链接使计划无法形成指纹，发布返回 `inputs-unclosed`；已暂存文件的父目录被指向工作区外的链接替换时，采集报告涉及的路径并回退。
