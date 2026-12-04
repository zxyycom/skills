### Case RESOURCE-EAGLE-REPLICA-PUBLICATION-001: 固定副本提交的锁、前置条件与回执

Tests:
- `test:12c19bf8090eb3a75a3db64859fc18808891b3b7f925a1c1e23fe38c8aa5bd5d`
- `test:2146a97a805f875f00e21f14bac7d49cec279ce24ed2b9ced5f0d9341d367617`
- `test:40f803295be60d3f74b067c4fe5f55eb83b38cc2f9ae289794b5c8553873bbcd`
- `test:6d531d517645cda8b14cc451baa5c369809bc7be2e55f436307c905434337d52`
- `test:df5905700ddad82403c10f6681a5e233e11e70b6fbc568434801f0db6a992a88`
- `test:f30fdf8651e61a3fdc0c01bc6831b5642acab806fca80e2ac07c0b3a220e4ee1`

Tags:
- `resource-records`

Contract:
- `sync` 在短编辑锁内取本地快照，同一固定目标只有一个操作者持有工作资格。占用立即报告，提交前须校验候选并持久保存回执。

Proves:
- 编辑锁占用时，操作返回 `EDIT_BUSY` 且无传输读写。进入合成提交时，同目标的回执锁返回 `REPLICA_BUSY`，此时作者仍可保存主 JSON。候选保留先前取得的完整快照。
- 守卫按原样传递调用者提供的旧固定原件摘要。明确未调用时不保留未知回执。已知旧快照、丢失确切版本均在 Eagle 副作用前拒绝。稳定事实比较允许标题编辑，拒绝请求回执换绑。
- 本地待发回执不可写时不调用替换，保持本地与替身目标字节。
- 两版超限历史正文阻止固定副本提交并报告各自的确切引用与长度。恢复同一超限快照后，普通确认仍可成功，显式展示返回超限报告，未写展示字段。
