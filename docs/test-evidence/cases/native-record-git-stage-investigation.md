### Case NATIVE-RECORD-GIT-STAGE-INVESTIGATION-001: 调查正文与资源的选择性 stage

Tests:
- `test:0acdc48dd7a68389b4b58df1764b091895e11ecad388f9e77a27f3fc278e77a8`
- `test:51e2039addb976c9e176869a41e03b5d8e759ba2a589e42606fbc5c044d876e7`
- `test:953d83051da93886e52a2e3cc5c53290c14b0cc009015b9713328aacd3aa5cff`

Tags:
- `record-rust`

Contract:
- 调查 stage 必须限定受管正文和资源 owner，不覆盖非目标 pending。

Proves:
- 真实 Git 验证调查资源删除、根缺失、受管／忽略资源、foreign owner 保护、canonical pending-only 定位和索引范围。
