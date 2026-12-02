### Case RESOURCE-EAGLE-SYNC-NAME-001: 仅名称同步及身份边界

Tests:
- `test:0f23042f3621b59f1829c29ddd310b0dba815bee6819f60031e29ac057e90099`
- `test:10a50d61c5dea083d1071a4106492e9df8339b2f5e2d3827aff020ed38d35113`
- `test:1dba03afd0baef771c22f883a6471eda498dcb3696168ff21d5d42c5b951ec40`
- `test:4925d35e00b9e4b24f2055a66b6e33a860132e4134dc7d33609cb39e886e9279`
- `test:8088f04f44c7eff0a1eef3385f32e5c2ed620420ac2ce6fba71e300c3d502b0c`
- `test:925eb2c6fefe5df44b3b024fbf430aea58d3809a8da6803cb7eb50929ec60534`
- `test:aa7626d306b8ca7b1147210d808cd3faaa5e85960a53936d50b3a9074ed8715b`
- `test:ac5afca19f58e3fb4c3c02cd87aba231ba5ce0bc3ad1c06c7009c4496e8073b4`
- `test:c321f3648dda915b62520553d75dab17ca2aaa51a2d3afa147e60d72efec26f8`

Tags:
- `resource-records`

Contract:
- 名称维护定位确切直接绑定条目，不读旧卡、不比较旧值；不改变业务索引、备注或原件。

Proves:
- 共享卡按单文件 `/main` 引用取当前标题；原件字节改变仍只发一次 id/name，索引和备注不变。
- 错库、目标引用歧义或目标沿革的当前版本指向不存在时拒绝写入；待处理展示计划不阻断仅修名，也不因此被完成。
- 手改名称被覆盖，而任意备注和标签保留、旧卡读取次数为零；写前失败、明确拒绝与保存后响应丢失分别报告，均不重发。无关旧回执或未命名资源不妨碍目标名称同步。
