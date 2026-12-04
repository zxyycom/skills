### Case RESOURCE-EAGLE-REPLICA-CONFIRMATION-001: 固定副本候选延迟确认并按需展示

Tests:
- `test:1296b6444ac33ff83be42a69a0d3831f8264ee0888dacf2854ffb330ab6c16a8`
- `test:fb0dcf0a79972d5c1ef42aab2b8e69a7bbcd41f2b55b571063a10da58d41a62f`

Tags:
- `resource-records`

Contract:
- `sync` 受理后保留候选，后续显式回查同库同 ID 的整文件摘要才能确认。显式展示使用回查确认的快照，无须重新替换固定项。

Proves:
- 合成 SDK 延后取源时，`sync` 返回目标 ID 和与候选实读字节相符的摘要，无原件读取或展示请求。重试报告同一待确认摘要，显式回查遇到 `BUSY` 时保留候选。取源完成后，再次回查确认相同摘要并删除候选，仍无展示调用。
- 普通确认和无需替换的再次提交均未触发展示，显式展示才调用展示接口，即使接口不可用也不重新替换。另在提交期间编辑主 JSON，随后显式展示仍采用固定副本正文，主 JSON 保留编辑。
