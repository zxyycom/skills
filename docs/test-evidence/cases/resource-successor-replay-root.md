### Case RESOURCE-SUCCESSOR-REPLAY-ROOT-001: 重试绑定声明的相对原件根而非机器路径

Tests:
- `test:456f681c214aed6c11826ecd4f9bb37ff23dfcdf9291432088aa19b2e0fc3e55`

Tags:
- `resource-records`

Contract:
- 相同请求键及内容字节不授权更换声明的原件根；搬库本身不能使同一请求失去重试身份。

Proves:
- 用已发布的请求键与原计划摘要分别改相对根（同名同字节）、改标题、原路径换字节：每次提交均报 REQUEST_CONFLICT，导入和索引替换次数不增加。仅复制库，在新位置恢复原相对根和原字节后，同摘要重试成功且不调用 Add 或替换索引。
