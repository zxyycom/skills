### Case RESOURCE-MEDIA-PACK-001: 图包详情保留声明顺序及确切输入版本

Tests:
- `test:4b08c58734716fc97ed8cc7e902e966adc1bca730c8c75e14fec120922fe37d2`

Tags:
- `resource-records`

Contract:
- 图包中的每一帧必须保持声明顺序，不能漂移到另一资源或版本。

Proves:
- 真实 CLI 读出三帧版本详情，按原声明顺序核对各成员 ID 与确切资源版本。
