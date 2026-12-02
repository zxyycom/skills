### Case RESOURCE-BATCH-PARTIAL-001: 部分应用保留已生效的前项

Tests:
- `test:041add89c5e447b0c340e0108709691b1cfc9e41bf54b37e1c2eb321f2b9f3d9`
- `test:1367aa8c73b247918b6f0dc53efbca75bd5077e3bad2a9624a8d601105c75bd8`
- `test:951e032fe1cafa83028c9a1f8655cfe669a55b8a52967cae155381f3d1180a62`

Tags:
- `resource-records`

Contract:
- 后置运行时前提不符时，不回滚已确认前项、不继续执行后项；CLI 必须给出非成功的部分应用观测。

Proves:
- 三项写入的中项使用错误旧值：检查逐项状态及停止；真实 CLI 新进程读到已发布前项，索引与卡相符，中项和尾项字节不变。
- 适配器以相同诊断文本分别报告明确拒绝和先前结果未知，批次分别标记未应用与未知，均保留已应用前项并停止后项。
