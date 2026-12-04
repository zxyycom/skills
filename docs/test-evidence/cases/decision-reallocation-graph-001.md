### Case DECISION-REALLOCATION-GRAPH-001: 连续重划不混淆中间记录的前后代

Tests:
- `test:025374744dd94acec46a154e4f4e555d828f0be04637abab0c1e17172d65924b`

Tags:
- `decision-records`

Contract:
- 连续重划可共享历史记录，索引图须保留其中间记录的前序与后继方向。

Proves:
- 构建连续两次重划的索引图后，中间记录有两条出边指向首代，两条入边来自末代。
