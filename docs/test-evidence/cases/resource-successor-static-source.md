### Case RESOURCE-SUCCESSOR-STATIC-SOURCE-001: 静态预检区分所交原件与沿用绑定

Tests:
- `test:8b28c271270e68426a5e6f9fa966e43a642a437b699bcad24aeff323bc7b317d`

Tags:
- `resource-records`

Contract:
- 静态预检报告实际所交文件的摘要和调用者指定的旧式引用，不分配后继引用，也不假装读到了基版原件。

Proves:
- 真实 CLI 对不存在的库分别预检显式首版、复用后继及点名换件；对照已知字节摘要，后继不返回结果 ref，改动已钉住的换件文件则退出失败。
