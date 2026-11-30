### Case TEST-EVIDENCE-PROJECT-SOURCE-PROBES-001: 快照指纹只接纳完整的探测结果

Tests:
- `test:c3c34755d557963af192008132b99f3de3841112285f356e7fe0ff710482f0a0`
- `test:ca7b2b54d4f9b0f2787a9a4cd848f2b5541ac1cb5710fd3d5d083fc315ec131d`

Tags:
- `repository-tooling`

Contract:
- 来源指纹依赖完整的 Git 路径枚举和非空的工具版本输出。Git 调试跟踪不改变指纹，枚举不完整或缺少版本时不返回指纹。

Proves:
- 开启 Git 跟踪时，真实临时仓库的指纹与关闭跟踪时一致。模拟 Git 退出 0 却报告目录无法遍历时，即使标准输出含有效路径也被拒绝。
- 分别让 Bun、Node、Cargo、rustc 探测退出 0、标准输出仅含空白而标准错误有文本；四种输入均因缺少对应版本而被拒绝。
