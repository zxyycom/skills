### Case RESOURCE-EAGLE-PLUGIN-PANEL-MANIFESTS-001: 固定索引插件提供 Eagle 面板搜索字段

Tests:
- `test:8e6ee25a42808be3054f98679f0ee3d3aec4c38d62be39fd442398c4717ab935`

Tags:
- `resource-records`

Contract:
- 固定索引服务和单次替换试验都在插件清单中提供字符串 `name` 和字符串数组 `keywords`。关键词可以为空；名称和关键词合起来至少有一个非空白字符。

Proves:
- 直接解析两份保留的历史制品源码清单，校验字段类型和至少一处非空搜索文本；不启动 Node 插件、监听器或 Eagle，也不证明发布包或面板发现结果。
