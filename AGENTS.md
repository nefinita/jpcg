# JPCG 开发指南（Agent）

本文件是维护者与 AI 的长期工作约定，不记录一次性修复过程。代码、配置和脚本是最新事实来源；本文件与它们冲突时先核实再更新文档。修改 `examples/jpcg_mowen/data/` 前必须阅读其中的 `AGENTS.md`。

## 项目与 workspace

JPCG 是剑网3 伤害计算器：Rust 2024 workspace（rustc >= 1.85）+ GPUI 桌面应用。`examples/jpcg_mowen/` 是当前打包对象；`examples/jpcg_app/` 是保留作对照的旧 Tauri v2 + React 19 + TypeScript + Vite 应用，不参与 GPUI 打包。

| 路径 | 职责 |
| --- | --- |
| `crates/jpcg_api/` | serde DTO 与 `HostEventsTable`，前后端契约单一来源，尽量零业务依赖 |
| `crates/jpcg_core/` | 单技能计算、配置/数据存储、host JSON 层、core FFI；不依赖门派实现 |
| `crates/jpcg_combo/` | 连招与战斗时间轴、期望/蒙特卡洛结算；rlib + 独立 cdylib |
| `crates/jpcg_gear/` | 配装目录、属性合成、有界/联合搜索、gear host/FFI 与 `gear-opt` |
| `crates/jpcg_compute/` | 批量 MC 后端：CPU/AVX-512 与 wgpu；不是独立更新模块 |
| `crates/jpcg_const/` | 等级常数、药品/食物常量；独立版本 |
| `crates/jpcg_update/` | App、data、模块库更新 |
| `crates/jpcg_updater/` | 独立更新器，替换主程序并重启 |
| `examples/jpcg_mowen/` | 莫问 GPUI 应用、技能定义、运行时机制宿主与自有数据（当前打包对象） |
| `examples/jpcg_mowen/data/` | 莫问技能、时序、配装、值集与数据生产材料；规则见其中的 `AGENTS.md` |
| `examples/jpcg_app/` | 旧 Tauri/React 桌面应用（保留对照，不参与 GPUI 打包） |
| `packaging/gpui/` | GPUI 打包模板（macOS Info.plist / AppIcon.icns、Windows NSIS 安装器与图标） |
| `server_tools/` | `manifest-gen`、`deploy-gen`、`forum`、`json-to-toml` |

## 每次修改的工作约定

- 先读相关实现、测试和现有未提交改动；不要覆盖、还原、暂存或提交用户已有工作，除非用户明确要求。
- 字段、注释和配置键沿用项目的中文/拼音命名，不在同一层另起一套中英文 DTO。
- 库代码禁止新增 `.unwrap()` / `.expect()`；错误经 `Result` 或明确的安全降级处理，panic 不得跨 FFI。
- 计算逻辑改动必须跑金标准；新增行为补针对性测试。金标准用于锁定既有数值，不能为了“修测试”随意改期望值。
- 每次修改都新增 `changes/YYYY-MM-DD-HHMMSS.md`，写明做了什么、为什么、关键决策和验证边界；发布时由脚本聚合进 `CHANGELOG.md`。
- 文档只保留长期事实或明确标注日期的证据快照。不要在长期指南里复制当前版本号、测试数量或临时机器路径。

## 常用命令

```sh
make build                 # release 编译 jpcg_mowen + jpcg_engine + jpcg_updater → target/<build>/
make package               # 当前平台打包（先 stage-data + data-manifest）
make verify-package        # 校验 dist/data_manifest.toml 与当前平台包
make check-all             # fmt、clippy、GPUI/workspace 测试、动态回归、当前平台打包与校验
make help                  # 全部目标；BUILD=release|debug、DIST_DIR、ARCH 等可覆盖

make stage-data            # 只整理运行数据 → dist/data/（不含 _template、skill-shots、raw-src、AGENTS.md）
make data-manifest         # manifest-gen 基于 dist/data 生成 dist/data_manifest.toml

cargo run --locked -p jpcg_mowen
cargo test --locked --workspace --exclude jpcg_app
cargo test -p jpcg_core -- golden
cargo test -p jpcg_combo -p jpcg_core
cargo test -p jpcg_gear --locked

# 旧 Tauri 对照前端（examples/jpcg_app/）：
npm ci && npm test && npm run build
npm run dev                # 仅 Vite，端口 1420
npx tauri dev              # 旧 Tauri 完整桌面开发模式
```

旧 Tauri 对照前端统一使用 npm 与 `package-lock.json`。不要只改本地命令就引入 bun/pnpm；迁移包管理器必须同时评审 CI、Dependabot、audit 和版本同步。

GPUI 打包由 `make package` 按宿主平台调用 `scripts/package-gpui.py`：macOS 生成安装到 `/Applications` 的 `.pkg`（`Contents/Resources/data` 随包），Windows 生成 NSIS 安装器（安装到一个文件夹，完成页可选桌面快捷方式），Linux 只生成便携 `.tar.gz`，不做安装器。`verify-package` 校验数据清单与当前平台产物；Windows 和 macOS 共用 `installers.yml` 构建发布包，Linux 保留 CI 源码构建和测试，便携包仅供本地自编译。

发布/数据工具的常用入口：

```sh
cargo run -p manifest-gen -- --version vX.Y.Z --data-dir ./examples/jpcg_mowen/data
cargo run -p deploy-gen -- --channel stable --version vX.Y.Z \
  --assets-dir ./release-assets --data-dir ./examples/jpcg_mowen/data --output ./stage
cargo run -p forum
JPCG_DATA_DIR=./examples/jpcg_mowen/data python3 examples/python_demo/jpcg_demo.py
```

## 架构与数值不变量

### DTO、host 与 FFI

- DTO 单源是 `jpcg_api`；Tauri `commands/types.rs` 只做 re-export。`load_config` 返回形状与 `CalculateRequest` 一致。
- core 分层：`type_set/` → `engine/` → `store/` → `host/` → `ffi.rs`；DTO ↔ core 转换集中在 `host/conv.rs`，不要另写平行转换。
- FFI 是句柄 + JSON：`jpcg_handle_create` / `jpcg_call` / `jpcg_last_error` / `jpcg_free_string` / `jpcg_handle_free`，ABI 版本为 1。方法名与 Tauri command 对齐。
- combo 与 gear 有各自独立 FFI；combo 专属方法不塞回 core，gear 动态任务必须配对 poll/cancel/release，退出时 release。
- 更新进度经 `HostEventsTable` / `jpcg_set_host_events`，前端事件名为 `update-progress`。
- Tauri lib 名是 `jpcg_app_lib`；`withGlobalTauri=true`，前端使用 `window.__TAURI__`，CSP 当前关闭。

### 桌面链接方式

- GPUI 的 Makefile 构建关闭 `embedded-engine`，从主程序同目录加载 `jpcg_engine` 动态库。单技能、面板、导数、排轴、配装、设备和搜索都走该库的 C ABI。配置、预设、编辑和更新仍调用 Rust host。默认 cargo run 内嵌同一请求路由。用 `make test-engine` 验证真实动态加载。
- `jpcg_mowen` 在应用层展开莫问技能定义，整理完整计算清单，并提交已解析的被动机制 ID；core/combo 不依赖门派 crate，也不按 profession/xinfa 分支。combo 只通过通用 `MechanismRuntime` JSON callback 调用应用机制；内嵌与动态引擎必须安装同一宿主实现，缺失或响应错误不得静默按无机制计算。
- 旧 Tauri 对照应用仍保留 static（默认）/ dynamic 双模式：`dynamic` 经 `commands/ffi_bridge.rs`、`gear_bridge.rs` 等加载模块，不能在动态壳里又静态链接计算引擎。
- 旧 Tauri 动态模式的 core 加载优先级：显式环境变量 → exe 同目录 `modules/` → exe 同目录 → target 候选。gear 使用 `JPCG_GEAR_LIB`，core 使用 `JPCG_CORE_LIB`。
- 新 DTO 能力若旧模块无法支持，要显式做能力探测并报错，不能静默走错公式。例如转换后的配装要求 `converted_attack_v1`。

### combo / timeline / gear

- combo 有期望与 MC 双通道；DOT 逐跳独立会心，MC 默认 50,000 路径。固定 seed 只保证同一有限样本下可比较，不等于真实概率的数学最优。
- HP：`max_hp > 0` 时使用 max/current，否则以 `target_hp` 为满血；全为零时旧连招击杀率恒为 1。timeline 的测量窗口有自己的满血重置语义，不要混用旧连招残血起点。
- 追加已损失生命真伤的唯一公式在 `JpcgConfig::lost_hp_append`：`已损失 = max - 结算后剩余`，伤害与真伤同扣血。
- 时序数据由 combat overlay 提供；加速、GCD、读条/引导、CD、形态、曲风、DOT、秘籍和奇穴不得在代码里按门派写分支。
- `jpcg_gear::player()` 是配装面板进入 core 的唯一适配器。`zhuanhua_gongji=Some(_)` 表示已转换并禁止旧 `atk_up` 再转换；`None` 保留旧公式与金标准。
- 联合搜索只有 `complete=true` 且 `stop_reason="exhausted"` 才能声称遍历完整；取消、超时、预算耗尽都不是全局最优证明。后端一致性、搜索完整性、统计精度分别验证。

## 路径与兼容细节

- 每个职业应用持有自己的 `data/`；当前莫问数据根为 `examples/jpcg_mowen/data/`。根目录不再维护共享 `data/`，新应用不得复制其他职业数值冒充真实数据。
- 应用数据根内布局为 `<profession>/{shuxing.toml, combat.toml, gear/}`，另有 `values/` 与 `_template/`；旧 `{shuxing,combat,gear}/` 仅保留读取兼容，技能编辑只保存到新布局。
- 数据根读取顺序：`JPCG_DATA_DIR` → macOS bundle 用户数据目录 → bundle Resources → exe 同目录 `data/`。高优先级数据损坏时应报错，不能静默回退到旧数据。Cargo 开发环境通过 `.cargo/config.toml` 指向莫问应用数据，不把源码路径编进二进制。
- `JPCG_DATA_DIR` 可指向数据根或旧 `shuxing/`；职业目录、旧 `combat/`、`gear/` 与 `values/` 按同级数据根解析。
- 职业目录选择、配装目录加载、默认配装生成、真实目录旧配装修复和属性规则校验都由 Rust host 完成。前端只传职业 ID／用户输入、保存并展示后端 DTO，不复制业务或计算规则。
- 新配置写入 CWD 下 `<profession>/saved_config.toml`，由内核校验心法 ID、创建目录并返回错误；按心法读取走同一路径。根目录旧文件仅供旧无参数接口兼容，导出当前配置不得先覆盖磁盘。
- `toml_input()` 自动追加 `.toml`，调用方不要重复扩展名。
- `player.jcsx` 是 `String`，前端清理数字字段时不得把它强制转成数字。
- GPUI 打包只携带运行数据：`make stage-data` 从当前应用的 `data/` 输出 `dist/data/`，只含 `values/` 与含 `shuxing.toml` 的职业目录；`_template`、`skill-shots`、`raw-src`、`AGENTS.md` 与系统垃圾文件不进包。不要在应用数据根里随手放松排除规则。
- GPUI 的运行期可写数据根用 `jpcg_core::data_paths::data_root_writable()` 解析（`JPCG_DATA_DIR` → macOS 用户数据目录 → exe 同目录 `data/`）；GPUI 会话文件也写该根下的 `mowen-session.json`。不要把 `CARGO_MANIFEST_DIR` 等编译机源码路径烧进运行期路径，也不要把临时构建产物提交到 `dev` 分支。
- 旧 Tauri 对照应用的 `tauri.conf.json` 的 `frontendDist` 与 updater `externalBin` 会在 app 编译时校验；旧 Tauri 应用不参与发布。`release.yml` 仅上传 Windows 安装版 exe 和 macOS pkg 到 GitHub Release，未接入旧更新服务器。

## 分支、版本与发布

- 线性模型：`release ⊂ beta ⊂ dev`。日常 feature/fix 从最新 `dev` 切出，经 PR、review 和必需检查后 squash 合入；不要直接推受保护分支。
- hotfix 从 `release` 修复后向前传播到 `beta`、`dev`。具体保护和 CI 约定见 `CONTRIBUTING.md`。
- 根 `Cargo.toml` 的 workspace version 是 core/release tag 来源；`jpcg_const`、`jpcg_updater` 独立版本。不要使用会误改独立版本的 `cargo set-version`。
- 发布统一走 `scripts/release.sh <alpha|beta|release>`、`scripts/sync-version.sh` 与 tag 触发的 release workflow；服务器布局见 `server_manifest.md`，脚本细节见 `scripts/README.md`。
- 未经用户明确要求，不执行 commit、push、tag、发布或部署。

## 文档索引与长期决策

- `README.md`：面向用户的功能、安装和构建说明。
- `CONTRIBUTING.md`：分支、评审、验证、版本与发布流程。
- `examples/jpcg_mowen/data/AGENTS.md`：莫问应用数据目录职责、录入契约、来源和验证规则。
- `docs/attribute-engine.md`：职业原始属性换算及证据边界。
- `crates/jpcg_gear/README.md`：配装目录、优化、CLI/FFI 与联合搜索。
- `docs/gear-full-benchmark.md`：完整穷举测速方法；`docs/gear-exhaustive-audit-2026-11-17.md` 是带日期的修复前审查快照。
- `server_manifest.md`：更新服务器 URL、清单和 stage 布局。
- `PLAN.md`：尚未完成的路线，不当作已实现能力。当前保留 JPCG 命名，仓库公开；数据授权仍需跟进。连招界面的器形／形态名称和面板规则由 combat 数据下发，内部 qifeng 结算模型保持兼容；场景扩展与资源引擎泛化不要顺手实现。
- `CHANGELOG.md` 与 `changes/`：历史证据，不是长期 Agent 指令；`.github/` 模板继续用于 Issue/PR。

核心引擎本身场景无关，PVE 主要是目标预设与数据模板；门派差异应落在 TOML，而不是 profession/xinfa 名称的条件分支。
