### Case RESOURCE-EAGLE-CURRENT-HISTORY-001: Eagle 日常查询不扫历史

Tests:
- `test:d08f27dca07f1ca66d4090042021349846c9c22c3ab4e5da9371d9bbff9d27fc`

Tags:
- `resource-records`

Contract:
- 没有当前指针时拒绝日常读；旧版历史只在显式准备中处理，当前查询不随历史长度增长。

Proves:
- 比较 1 条和 12 条旧历史：无指针时只探测指针，显式预演无写入且应用提升已有末端；损坏非当前祖先仍能按标题查询，transport 只使用指针标签和当前对象 ID。
