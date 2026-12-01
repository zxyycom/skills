### Case RESOURCE-SUCCESSOR-LEGACY-PREFIX-001: 被拒后继不留下旧批次前缀或改变冻结选用

Tests:
- `test:4e1905b5afc4e1f38890d72776b79d0dc54c0e17dd729f599987d55e21e6b8d8`

Tags:
- `resource-records`

Contract:
- 带后继的新式请求不能部分写入旧式 Markdown 编辑；拆出的合法旧写法仍可执行且不改变项目选用。

Proves:
- 真实 CLI 对已建索引的工作区拒绝混合批次；逐字节比较索引、资源卡、冻结包和集合选择；单独应用同一前缀后重新 show 核对标签、重验索引，冻结包和集合仍不变。
