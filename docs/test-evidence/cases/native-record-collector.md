### Case NATIVE-RECORD-COLLECTOR-001: Cargo 原生测试实体采集

Tests:
- `test:0e5406749c599de832a81dd491bd72208d966f0cb7bd29e021d18f5a80810db0`
- `test:6314a0ef63ea947e8e2a30bec20657177e50841568b085143bac523de54fedad`
- `test:7d64416438952d5100295605b714e508d842084977b12395528475d050836b16`
- `test:83eb671191e3cde8d96a939daca624fdca3fe61c37eeed04d8deeb7f74504b07`
- `test:ab0432d760d02d372ee9ca9e277a14a7f0a1519c0a261a5045399087bb703717`

Tags:
- `record-rust`

Contract:
- 实体快照须识别真实原生 target 与节点，来源指纹须覆盖原生测试 fixture，并拒绝不完整或畸形输入。

Proves:
- 私有 Cargo package 和畸形消息覆盖节点、ignored、selector 与元数据。修改独立 fixture 会改变指纹，修改无关 Markdown 不改变指纹。
- 分别观测到 `cargo +1.98.1 --version` 与 `rustc +1.98.1 -Vv`，不限定两次调用的先后。为两个子进程设置不存在的 `RUSTUP_TOOLCHAIN` 后，真实探测仍得到与基线相同的指纹。
