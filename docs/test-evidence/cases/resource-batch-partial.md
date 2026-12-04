### Case RESOURCE-BATCH-PARTIAL-001: 部分应用保留已确认前项并停止其余操作

Tests:
- `test:1367aa8c73b247918b6f0dc53efbca75bd5077e3bad2a9624a8d601105c75bd8`
- `test:951e032fe1cafa83028c9a1f8655cfe669a55b8a52967cae155381f3d1180a62`

Tags:
- `resource-records`

Contract:
- 后置运行时前提失败或结果不明时，不回滚已确认前项，也不继续后项。

Proves:
- 真实 Markdown CLI 的三项请求在第二项旧值不符后返回已应用、未应用、未执行；另一个进程可读到前项持久效果，中项和尾项卡片不变。
- 替身适配器报告中项结果未知时，批次记录 `Unknown` 保留前项，只准备到中项且不提交后项。
