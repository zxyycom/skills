### Case RESOURCE-MARKDOWN-LOSSLESS-EDIT-001: 资源 Markdown 标签改写保护无关字节和用途选择

Tests:
- `test:7417eadb3c04d3ecd947ee14381bac8a03ac39c8b59562bf4d90c9e52e3ff6a9`
- `test:844ed37ca687398e221b52733c6a513204008436262af8ea2036203b214fdc59`

Tags:
- `resource-records`

Contract:
- 改标签时不能重写无关正文、扩展字段与项目用途选择。

Proves:
- 实际发布后核对卡片非标签字节和用途选择保持、索引回读新标签；独立改写探针对照块式与缺失标签时的完整预期字节。
