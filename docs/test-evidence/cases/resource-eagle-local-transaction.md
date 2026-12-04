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
- `test:c29c7d39e01c079692192dc8aac448d04d783423d61c6959d8d575428a0b981d`
- `test:d5db35bf7844e87b4bce4922a4f8e1ab3d31c6a3c1f56dbb984572c81ed3dde9`
- `test:d68277cfaa055de762ed6a8b932a483672f3ca0360ded450842ccab8c5bac215`

Tags:
- `resource-records`

Contract:
- 编辑锁内按最新本地原字节复核根守卫，原子保存整批；Eagle 媒体操作在锁外，逐键认领及回执独立于本地提交。
- 正常 Add 的原生条目 ID 可供同批图包引用。`originalVerified` 记录本次执行的原件验真。

Proves:
- 独立 Auto 作者可以在第一次导入期间继续编辑并先领号。等待中的请求重新规划而不丢失原观测引用，同键在办不重复导入。重放已提交结果报告 `originalVerified: false`。多项导入期间不逐项保存主索引，改源后重复键拒绝，输入摘要失配不调用媒体。
- 备妥回执后，用临时目录阻挡导入前的下一次回执写入：结果为未应用而非未知，不调用 Add，主索引字节不变。恢复回执后才允许首次 Add；若 Add 已发出但丢响应，找不到唯一候选保持未知，验真后可复用而不重导。
- 根守卫用原字节计算；只改空白即可失配。媒体前不调用，媒体后单列已确认导入和未提交本地索引，作者写入的字节不被覆盖。独立高水位阻止倒退后的分配。
- 正常 Add 后，替身禁止读取条目或原件，登记仍以唯一一次 Add 返回的条目 ID 提交，本机报告 `importStatus: confirmed`、`localCommitted: true` 和 `originalVerified: false`。同批图包保存该版本的确切引用和本地源摘要。
- 替身从 Add 提供的路径取原件，并按请求中的登记标记返回候选。模拟丢失回执后，错误字节不占号，修正字节后按原条目 ID 验真并提交，报告 `originalVerified: true`，不再 Add。
- 导入已确认但主索引原字节守卫失配时保留回执，报告 `originalVerified: false`。展示覆盖备注并改名后，错误条目 ID 或错误字节仍拒绝，验真通过才提交且不重导。未确认时，仅有标签、缺登记备注或登记键冲突均不足以复用。
- 已提交回执可以从确切索引绑定补足原名；原导入引用与最终编号可以不同，身份冲突时不提交。
