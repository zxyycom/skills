### Case RESOURCE-EAGLE-REPLICA-PUBLICATION-001: 显式发布按目标串行并独立报告展示

Tests:
- `test:09dc867592ab9412ecce693134b0a34132e241b0039bc19525b7269877cba2a8`
- `test:12c19bf8090eb3a75a3db64859fc18808891b3b7f925a1c1e23fe38c8aa5bd5d`
- `test:2796c0a580b8f5ef1335432ea2e14d0a809b7094e8fb07fd2d4e4f70520e6d11`
- `test:40f803295be60d3f74b067c4fe5f55eb83b38cc2f9ae289794b5c8553873bbcd`
- `test:5516e7a4dacbb6f3531e339f368aab15ac22cac45821c94d4115e7fdc8f07d11`
- `test:6d531d517645cda8b14cc451baa5c369809bc7be2e55f436307c905434337d52`
- `test:ae846e6b60448088f7da9375bff392f2e56db5868a7d4dcf6764e167d709dc0a`

Tags:
- `resource-records`

Contract:
- 显式发布只在短锁内取本地快照；同一固定目标的发布与展示串行；稳定 SDK true 确认发布，不作常规回读。

Proves:
- 写入挂起时作者可保存；等待者随后发出最新快照；SDK true 不触发原件回读，展示失败不回滚且可单独补展示。
- 提供的是旧固定原件摘要，不是本地字节 revision；替身明确拒绝不产生未知回执；已知旧快照与丢失确切版本的分叉均先于 Eagle 副作用拒绝。
- CLI 要求显式固定条目，拒绝非法摘要，无可用写会话时以分阶段 JSON 和非零退出报告未调用，主 JSON 与目标库不变。
- 发布期间作者改写本地数据，展示报告仍指向已发布快照的媒体；单独补展示不需替换。把已发布请求回执改绑到另一确切 ref 被判为分叉，不产生第二次替换。
