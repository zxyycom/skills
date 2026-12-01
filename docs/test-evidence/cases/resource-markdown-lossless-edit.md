### Case RESOURCE-MARKDOWN-LOSSLESS-EDIT-001: Markdown 标签无损修改

Tests:
- `test:7417eadb3c04d3ecd947ee14381bac8a03ac39c8b59562bf4d90c9e52e3ff6a9`
- `test:844ed37ca687398e221b52733c6a513204008436262af8ea2036203b214fdc59`
- `test:ed6ef2ca3be11ccfd727ad4d64f9c9bda3905b24c09f842d307aee7a1580ea4c`

Tags:
- `resource-records`

Contract:
- 只公布可无损表达的标签修改；不改卡片无关内容、扩展字段和项目选用。

Proves:
- 在真实卡和索引上检查非标签字节、选用和改后标签；覆盖块式、缺失标签与会丢失行内说明的卡片，拒绝时卡和索引不变。
