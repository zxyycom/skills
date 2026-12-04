### Case NATIVE-RECORD-INVESTIGATION-IDENTITY-001: 调查身份操作的共享资源与历史边界

Tests:
- `test:0be58a2b3a8b3ad6d2b0822133d53bd04ebcf05ff3426e3dadd212ff819755db`
- `test:1be2551068f1dbd2f5f6f17176cd1d5aa098007c969e0a9a208a3ec7b937b00d`
- `test:2cb229d38e0af08f4f36e2969685ac10b1a5fc84d257a9b6626381bd180867a8`

Tags:
- `record-rust`

Contract:
- 调查身份操作不得误删共享或未受管资源，也不得把损坏的历史索引视为空。

Proves:
- 私有事务拒绝删除共享 owner；改名迁移 owner，保留资源字节并更新消费者正文链接和索引。
- 真实私有 Git fixture 分别验证 ignored 的未受管文件与候选保持，以及 HEAD 索引无效时报 `history-index`、保持候选。
