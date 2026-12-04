### Case DECISION-RENAME-RELATIONS-001: Rename 改写正式引用并拒绝来源漂移

Tests:
- `test:ace078cbf203c835d7f02c733fb568d9c7c20c08e23edfc125fcbdd8e2b575fc`

Tags:
- `decision-records`

Contract:
- 正式改名应改写发布索引可见的正式引用来源。

Proves:
- 正式引用来源漂移时，事务拒绝并以 `reference-stale` 指出该引用者；索引、引用者和原归档字节不变，不创建新归档路径。恢复引用正文后事务提交，新归档路径存在，引用正文含新 ID、不含旧 ID，发布索引中的引用也指向新 ID。
