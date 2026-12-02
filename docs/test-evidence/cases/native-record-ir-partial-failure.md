### Case NATIVE-RECORD-IR-PARTIAL-FAILURE-001: 资源移动后的写入部分失败

Tests:
- `test:1c41042855ea1d97e66a4f67cc3bd95694c492f33fc494c21403def1bd326c1b`

Tags:
- `record-rust`

Contract:
- 资源移动后写入失败须如实报告已完成和未知路径。

Proves:
- Unix 真实 batch 在资源移动后触发受控文件写入失败：逐项结果保留已写路径、未知目标、写入诊断并报告后项未执行；实际资源已迁移，新正文路径只有空文件，旧正文和索引未变。
