### Case DECISION-ARCHIVE-SHORT-BATCH-HISTORY-001: 归档短命令和 YAML 动作同受历史门禁

Tests:
- `test:8933dd9fd4b6707797bd7051c6f42d46bbf845830b0b011ccc6226974100c70d`

Tags:
- `decision-records`

Contract:
- 已有 Git 基线中尚未记录的决策归档须使用专用保留历史确认；短命令与 YAML 不降低门禁。

Proves:
- 真实独立 Git fixture 无确认时均报告同一未记录历史诊断，来源与索引不写。带确认时均归档同一身份，领域结果、Markdown 和索引逐字节一致。
