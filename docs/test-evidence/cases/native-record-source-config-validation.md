### Case NATIVE-RECORD-SOURCE-CONFIG-VALIDATION-001: 多来源配置不得作为默认写入路由

Tests:
- `test:0ebed6e86b7bd91c6904f7b2a96efb3290dc9dfe1f6013efe9c82eb6e5b59880`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 读取可聚合来源，默认写入 key 必须指向单一来源。

Proves:
- 同一份两种来源配置以单源为默认写键可加载；仅将 `defaultWriteKey` 改为已存在的多来源组后加载返回 `config-error`。
