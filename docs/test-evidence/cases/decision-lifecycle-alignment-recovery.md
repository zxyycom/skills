### Case DECISION-LIFECYCLE-ALIGNMENT-RECOVERY-001: 对齐前必须显式恢复缺失索引

Tests:
- `test:1ebf5b4c16c8f571699c666c89cdfbbb1cb4f1d5d996316e669093704a3b575b`

Tags:
- `decision-records`

Contract:
- mark-aligned 依赖可信发布索引，缺失时不隐式重建。

Proves:
- 真实短 mark-aligned 与 YAML action 在缺索引时都拒绝且不写来源；分别显式 sync-index 后，两入口给出相同的领域结果，正文及 aligned 索引逐字节一致。
