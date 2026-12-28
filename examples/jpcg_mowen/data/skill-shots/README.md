# 莫问技能素材

构建和测试只需当前仓库。`mowen-final.json` 供技能倍率回归和写回脚本读取，`out/` 保留既有 OCR 快照。请将新识别结果输出到独立工作目录，经人工核对再更新校准数据。

## 来源与校验

正式服 50 级截图来自 JPCG 提交 `48bd51bd58017b2fdec42ac987b1c3be4f5a68b5` 的本目录。75 个图片路径包含 8 个重复的秘籍页，归档保留原有相对路径。旧审核文档中的 `skill-shots/莫问/` 对应素材库的 `mowen/live-50/skill-shots/莫问/`。

获授权的维护者可在项目根目录旁检出私有素材库。下面的命令只取本次莫问快照。

```sh
git clone --filter=blob:none --no-checkout https://github.com/nefinita/jpcg-assets.git ../jpcg-assets
git -C ../jpcg-assets sparse-checkout set mowen/live-50
git -C ../jpcg-assets checkout --detach 27e0b184b95963b5a6d8e6ed7302beb8d12e6490
(cd ../jpcg-assets/mowen/live-50 && shasum -a 256 -c SHA256SUMS)
```

`SHA256SUMS` 的 SHA-256 为 `7944539a53bee9a39c59d14ec50016d748942609ff01335e0b9b2b921221f55f`。核验覆盖 75 个截图路径和 4 份 JSON。原图不参与应用打包，无需在 CI 中配置私有库凭据。
