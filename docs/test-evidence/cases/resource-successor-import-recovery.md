### Case RESOURCE-SUCCESSOR-IMPORT-RECOVERY-001: 已导入未发布时只复用可核实原件

Tests:
- `test:449f53cbfe6c5fe163795c2ace16299bdd2e780bf7c4cd3b63e4235e8db62ffe`

Tags:
- `resource-records`

Contract:
- 导入成功但未收到回执，不授予第二次导入；已发布的首版重放不能倒转后续版本。

Proves:
- 丢失 Add 回执时资源为空且上界为零；同摘要重试后共一次 Add，随后建立新版再重放首版仍保留两版标题、当前引用和写入次数。
