### Case RESOURCE-SUCCESSOR-SDK-CAS-001: CLI 发现预检后的手工改动就停止更新

Tests:
- `test:16c9e2e2d347a50a1e351f1394cdd5985e5189069495486971a0f75a5511a346`

Tags:
- `resource-records`

Contract:
- 更新前重读的名称与备注必须符合已发布计划；不将写前核对视作服务端原子条件写。

Proves:
- 预检并发布计划后，分别把名称、备注改为手工值；同步均拒绝，两种实况都未被覆盖，Web 更新次数为零。
