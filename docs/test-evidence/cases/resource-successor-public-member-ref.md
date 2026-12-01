### Case RESOURCE-SUCCESSOR-PUBLIC-MEMBER-REF-001: 发布回执和原卡的主文件引用可直接用于取件

Tests:
- `test:c7fab2ca481987636fe9b6d7ae7e732f1d7cbf2a7a3699ea4354097743ed8efa`

Tags:
- `resource-records`

Contract:
- 单文件版可按整版取件，多文件版须给主文件可取件的 main 引用；展示引用不改变原件出处。

Proves:
- 离线发布复用后继，比较预览、回执及主卡版本列表；回执须恰有一个或两个成员，按每个成员引用核对返回 ref、SHA-256 和取件字节。多文件版另拒整版取件；不重新导入或改变登记键、原始引用。
