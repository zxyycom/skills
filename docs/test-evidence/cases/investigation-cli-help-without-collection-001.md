### Case INVESTIGATION-CLI-HELP-WITHOUT-COLLECTION-001: 调查 show 帮助不读取集合状态

Tests:
- `test:9be6cc566c92e613ead2184d12dafdfe71937c7f4895986be1240c2526362369`

Tags:
- `investigation-report`

Contract:
- 调查 CLI 的 `help show` 不要求当前目录有工作区或调查集合。

Proves:
- 真实程序从空临时目录执行 `help show`，退出 0 且 stdout 非空。
