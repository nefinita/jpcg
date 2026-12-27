# v2.2 发布前核对（2026-12-27）

本次以远端 Tauri 多心法分支为准。开发树 `8ddb744` 的 workspace 版本为 `2.2.0-alpha.1`。GitHub 最新公开版本为 [v2.2.0-beta.1](https://github.com/nefinita/jpcg/releases/tag/v2.2.0-beta.1)，没有 beta.2 标签。以下结论只适用于这些提交。

## 分支历史与实际内容

| 比较方向 | 两侧独有提交数 | 默认合并模拟冲突路径数 | 已核实的内容基线 |
| --- | --- | --- | --- |
| release `1a8368b` → beta `05113e2` | 2 / 15 | 68 | beta 上 `685c777` 与 release 文件树完全相同 |
| beta `05113e2` → dev `8ddb744` | 15 / 110 | 82 | beta 提升提交 `9d2d594` 相比 dev 的 `fe36af6` 只少 18 份旧 `changes/` 文件 |

两组 Git 公共祖先都是 `65e3da1`。beta.1 标签指向 `e3c10cf`，与 beta 头 `05113e2` 文件树完全相同。由 `9d2d594` 到 `05113e2` 仅增加 CHANGELOG 章节并替换版本字符串，包含前端 mock 版本。现有内容没有显示 release 独有的业务补丁需要强行回灌。

## 下一次提升

以 `fe36af6` 为已核实的源码基线，dev 后续有 50 个提交。以下命令只生成临时树对象，不移动引用，不修改索引和工作目录。

```sh
git diff --exit-code 1a8368b 685c777
git diff --exit-code e3c10cf 05113e2
git diff --exit-code 9d2d594 fe36af6 -- . ':(exclude)changes/'
tree=$(git merge-tree --write-tree --merge-base=fe36af6 05113e2 8ddb744) &&
  git diff --stat 8ddb744 "$tree" &&
  git diff --name-status 05113e2 "$tree" -- changes/
```

模拟无冲突。与 dev 相比，结果保留 beta 的 CHANGELOG、版本字段及 18 份历史记录的清理。与 beta 相比，新引入 45 份变更记录。提交有变化时应重做比较。

1. 在最新 beta 上准备内容提升 PR，逐项核对补丁和版本元数据。禁止把实验分支内容一并提升。公测验收完成后再以同样方法准备稳定版 PR。
2. beta 现存 74 份 `changes/*.md` 的路径与 CHANGELOG 的 `[2.2.0-beta.1]` 章节来源集合完全相同，逐份比对也确认正文已收录。`scripts/release.sh` 会聚合目录内所有 Markdown。发布准备时先核对内容，排除已收录且未变化的记录，另保留新变更。
3. `scripts/release.sh beta` 的默认推断只把 alpha 后缀改成 beta.1。当前 beta 已是 beta.1，不能靠默认推断递增。正式授权发布前应确认目标版本、标签可用性和准备分支内容。脚本会提交、推送、创建 PR 并推送标签。

## 验收边界

[dev 的三项 CI](https://github.com/nefinita/jpcg/actions/runs/51402312041) 均在 Ubuntu 运行。[8ddb744 的发布流程](https://github.com/nefinita/jpcg/blob/8ddb744e775e1fa42ce1eed6b358fa30f86872c2/.github/workflows/release.yml) 使用默认 static 模式和 `tauri build --no-bundle`，上传独立主程序、更新器等附件。beta.1 的模块附件和 [原部署清单生成器](https://github.com/nefinita/jpcg/blob/8ddb744e775e1fa42ce1eed6b358fa30f86872c2/server_tools/deploy-gen/src/main.rs) 仅覆盖 core、update、const、gear。动态构建还需要 combo。应将静态程序、安装包和完整动态目录逐项记录，不能用一类产物的结果代替另一类。

| 正式候选验收 | Windows x86_64 | macOS aarch64 | Linux x86_64 |
| --- | --- | --- | --- |
| 安装、首次启动、内嵌前端和心法数据 | 待验 | 待验 | 待验 |
| 保存并重启读取，写盘失败明确报错 | 待验 | 待验 | 待验 |
| 动态目录加载、排轴和配装，缺库明确报错 | 待验 | 待验 | 待验 |
| 旧版升级、重启保留配置、下载失败恢复 | 待验 | 待验 | 待验 |

逐平台记录候选提交、包名、校验和、系统版本、日志和实际加载路径。使用独立测试数据与测试更新通道，避免覆盖日常存档。先运行静态程序，再在独立目录验证动态程序与配套模块，清除开发环境的路径覆盖，防止误用本地构建缓存。

## 本地源码验证

在 macOS 独立工作树、无外部 `JPCG_DATA_DIR` 覆盖的环境下，`make test BUILD=debug`、`python3 scripts/test-values-dynamic.py`、`python3 scripts/test-gear-dynamic.py` 和 `make frontend-test` 通过。覆盖工作区测试、金标准、配置写盘失败、动态 Tauri 桥接、快照恢复、配装 FFI 和 178 项前端测试。此处没有安装或升级正式候选包。

复现时注意 Cargo 也会读取父目录的 `.cargo/config.toml`。将工作树嵌入其他 checkout 可能引入不兼容的战斗数据。全局强制指定数据路径也会干扰预期无数据的动态桥接测试。请使用独立目录并在移动后重建引用编译期测试路径的产物。

## 候选分支补充核对

两个准备分支共用 Tauri 代码及数据，分别核对目标分支、版本与更新通道。开发树与 beta.1 都只含莫问的真实心法文件。相比 v2.1.0，26 份额外的旧版 130 级心法文件已在开发期移出。评审时请单独检查旧数据共存、用户自有配置与默认值集，不能把旧心法当作 50 级数据发布。

本轮候选修复了正式通道相对路径重复拼接，补齐 combo 模块，并将更新清单限定为运行数据。PR 构建产物只供验收。合并 beta 后须再核对正式版草稿与已合入的代码、数据和依赖一致，并记录平台实测结果。

## 心法供应与升级回归

官方只维护莫问，接受社区向本仓库提交其他职业前端，并提供[接口文档](profession-development.md)和[AI 提示词](profession-ai-prompts.md)。截至 2026-12-27，社区贡献的[无方前端 #172](https://github.com/nefinita/jpcg/pull/172)仍为面向 v2.3 实验分支的草稿，不在本次发布范围内。合成心法位于文档目录，发布数据只包含莫问与公共值集。

针对 [#173 的升级反馈](https://github.com/nefinita/jpcg/pull/173#issuecomment-8113666016)，使用临时目录模拟用户旧布局 130 级与随包新布局 50 级同时存在。列表和技能选择用户版本，缺少属性规则时明确报错。损坏的用户文件不会被随包版本掩盖，移走用户文件后才选择随包版本。该回归覆盖文件读取逻辑，三平台实际升级仍需按上表验收。
