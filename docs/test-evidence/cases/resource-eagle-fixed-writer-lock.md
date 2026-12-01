### Case RESOURCE-EAGLE-FIXED-WRITER-LOCK-001: 固定索引写入互斥

Tests:
- `test:4020509872bda63a44305c40036485bc9bcb7c591264cd4c9831f3291eadf127`

Tags:
- `resource-records`

Contract:
- 同一绑定只允许一个写入方进入准备。

Proves:
- 同一库的第二个适配器在首个持有锁时准备失败且无替换；释放首个适配器后第二个可准备。不证明真实多进程锁或崩溃恢复。
