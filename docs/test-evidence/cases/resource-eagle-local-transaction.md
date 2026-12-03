### Case RESOURCE-EAGLE-LOCAL-TRANSACTION-001: 本地批次短锁与独立导入回执

Tests:
- `test:0ede0ca5a3e4b939f4764285405137143260a8f3f53e678ce8a743611a3924d7`
- `test:4669d308c895955d8a061b9f3ba3ef3f9fefc8e73595a1d26973cfd76a454f4c`
- `test:5407a6b09f7209fef5f6f08c3530a9f2035b7813fbcc91651cd9aa9d3dbb273a`
- `test:54cf1ec4659deb363d1a9402adba5f462c51f6cd621ca3e5c9600186d1d991f2`
- `test:56e004c0500b682c76af6d1ff3e2aeccfea3a0f4f3b84bd80e5517164cea776e`
- `test:578c6d7f885da011578d9fe46d0a9076a897a056b519307408ebaa1d91757cd9`
- `test:8baa60fb909f0f05dff0d29a063b1c40c80ed41ecb41e8db1871faaae46dc398`
- `test:ad826437a7552e9420c03553530df7c646d7b97a1ad27905979b3f0a7c1ca530`
- `test:c7cbfcaea35d1ca5164f70ae09a246e5810d17c97358067ece8978f9a345453e`
- `test:d5db35bf7844e87b4bce4922a4f8e1ab3d31c6a3c1f56dbb984572c81ed3dde9`
- `test:d68277cfaa055de762ed6a8b932a483672f3ca0360ded450842ccab8c5bac215`

Tags:
- `resource-records`

Contract:
- 编辑锁内按最新本地原字节复核根守卫，原子保存整批；Eagle 媒体操作在锁外，逐键认领及回执独立于本地提交。

Proves:
- 独立 Auto 作者保留连续且不同的编号；同键在办不重复导入；多项导入之前与期间不逐项保存主索引，改源后重复键拒绝，输入摘要失配不调用媒体。
- 首次锁超时不认领、不调用媒体、不改主文件；丢响应后找不到唯一候选保持未知，验真后可复用而不重导。
- 仅改变主 JSON 空白即使根守卫失配；媒体前拒绝调用，媒体后保留确认回执。独立高水位阻止倒退后的分配。
- 原生 Add 请求携带登记标识并消费同名原件；模拟丢失回执后仅复用由条目 ID 和原件字节验真的原件，不发生固定索引发布。
- 展示覆盖旧备注后，已确认回执或确切索引绑定仍能验真；拒绝异 ID、异登记键、异原名、错误摘要及仅有标签而无可信身份的候选，不重复 Add。
- 已提交回执可以从确切索引绑定补足原名；原导入引用与最终编号可以不同，身份冲突时不提交。
