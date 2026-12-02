### Case DECISION-STAGE-ARGV-SCOPE-WIRING-001: Stage 参数解析与 scope 接线保留调用方暂存字节

Tests:
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`

Tags:
- `decision-records`

Contract:
- CLI 将带 Markdown 后缀的 name 与 scope 交给对应暂存行为。

Proves:
- 真实 CLI 用 record.MD 选择记录：index 只暂存所选索引投影；domain 暂存所选正文，保持索引字节且不纳入未选正文。两次 JSON 分别报告 index 和 domain。
