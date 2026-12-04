### Case RESOURCE-EAGLE-REPLICA-CONFIRMATION-001: 固定副本候选延迟确认并按需展示

Tests:
- `test:355a91a25b3fa5737ec6727b2b9f503fb3ac06555682cacaa7bc37c1f7e6f66c`
- `test:fb8cf95e1cbb7b6e67dc49e9d0bc8f3bd64c868f5da66776d2af03d22387033a`

Tags:
- `resource-records`

Contract:
- `sync` 受理后保留候选，后续显式回查同库同 ID 的整文件摘要才能确认。显式展示使用回查确认的快照，无须重新替换固定项。

Proves:
- 合成 SDK 延后取源时，`sync` 返回目标 ID 和与候选实读字节相符的摘要，无原件读取或展示请求。重试报告同一待确认摘要，显式回查遇到 `BUSY` 时保留候选。取源完成后，再次回查确认相同摘要并删除候选，仍无展示调用。
- 已确认而无变化时再次提交不再回读或替换，也不触发展示。提交后另行编辑主 JSON，随后显式展示仍采用固定副本正文，无额外替换，主 JSON 的原字节摘要不变。
