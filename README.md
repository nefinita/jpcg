# JPCG - 剑网3 PVP 伤害计算器

> **精确计算每一发伤害，科学规划连招，轻松掌握击杀线。**
>
> **版本**: v2.2.0-beta.2 | **更新日期**: 2026年11月
> **适用平台**: Windows / macOS / Linux

---

## 📖 工具简介

JPCG 是一款专为剑网3 PVP 玩家打造的桌面端伤害计算工具。从面板属性录入、目标防御设定、阵眼奇穴增益，到全技能伤害计算、连招击杀概率分析、技能数据编辑，覆盖 PVP 伤害计算的完整链路。

与网页版计算器不同，JPCG 采用桌面原生应用架构，数据本地保存，切换页面不丢失，离线可用，毫秒级响应。支持所有心法，数据文件随版本持续更新，社区论坛互通配置。

---

## 🚀 核心功能

### 📊 全门派 PVP 伤害模拟

完整实现从属性输入到伤害输出的全链路计算：

| 模块 | 输入项 | 说明 |
|------|--------|------|
| **面板属性** | 基础属性、基础攻击、会心等级、会心效果、破防等级、武器伤害 | 裸面板数据 |
| **目标设定** | 外功防御、内功防御、御劲等级、化劲等级、减伤比例、目标血量、目标最大/当前血量 | 模拟竞技场目标（最大/当前血量驱动追加真伤与击杀线） |
| **阵眼增益** | 基础攻击% / 会心% / 会效% / 破防% / 无视防御% / 伤害提升% | 6 项增益自由调节 |
| **系数设置** | 破防系数 / 会心系数 / 会效系数 / 化劲系数 / 防御系数 / PVP 全局减伤 | 默认填充公式常量，支持深度调参 |

- **数值集（值集）切换**：默认换算常数抽成 `data/values/` 值集（内置「体验服·苍生铸世一测」「正式服·130级」），
  界面下拉选择后按值集自动 seed 系数；手动改过的系数不会被覆盖，选择随配置持久化
- **数据热更新**：值集随数据通道（`data_manifest.toml`）下发，更新后界面自动刷新；
  core / combo 动态库按快照 mtime 校验，无需重启即可生效

**伤害公式链路**：

```rust
// 简化示意：完整计算链
攻击力 → (1 + 破防加成) → 会心判定 → 会效加成
    → 目标防御减免 → 化劲减免 → PVP 全局减伤 → 最终伤害
```

- 支持 **Dot 持续伤害** 完整计算
- 填写属性时 **实时显示** 会心率、破防率、减伤等关键指标
- 切换心法自动填充对应倍率参数

### 🔗 连招规划与击杀概率分析

从单技能计算升级为完整的连招模拟系统：

- **拖拽式编排**：基于 `@hello-pangea/dnd`，从技能池拖拽技能组成序列，支持拖拽排序
- **技能池动态加载**：自动读取当前心法全部技能，右键 ⭐ 标记最爱，快速筛选
- **每步伤害明细**：期望伤害 / 会心伤害 / 不会心伤害，逐条展示

**击杀概率曲线** —— 蒙特卡洛模拟（50,000 条随机路径）：

- 会心按技能判定，**Dot 逐跳独立判定**，每条路径按实际血量实时结算
- 追加真伤（已损失生命值 × 系数）随血量损失实时递增，伤害与真伤同扣血
- 击杀率 = 击杀路径占比，确定性无质连招给出精确 0/1

```rust
// 击杀率计算示意（简化）
for _ in 0..50_000 {
    let mut hp = target_hp;
    for step in combo {
        let dmg = if crit(&step) { step.h } else { step.g }; // Dot 逐跳判定
        let lost = append_lost_hp(max_hp, hp - dmg);         // 追加真伤
        hp = (hp - dmg - lost).max(0.0);
        if hp <= 0.0 { kills += 1; break; }
    }
}
kill_prob = kills / 50_000
```

输入目标血量（可选填最大/当前血量）后生成概率曲线图，直观回答"这套连招打多久能杀"。

- **每步伤害柱状图**：recharts 图表对比各技能贡献
- **单步微调**：每个技能可独立调整攻击、会心、破防等 8 项参数，模拟不同 buff 覆盖
- **预设管理**：保存 / 加载 / 删除多套方案，实战前提前规划

### ✏️ 内置技能编辑器

无需打开文本文件，在应用内直接维护心法数据：

| 可编辑内容 | 具体字段 |
|------------|----------|
| **心法信息** | 名称、基础属性（根骨/力道/身法/元气）、攻击/破防/会心倍率、版本号 |
| **技能数据** | 技能名称、基础伤害、伤害系数、武器系数、会心加成、无视防御/化劲/减伤、真实伤害 |
| **Dot 参数** | Dot 标识、Dot 数值、Dot 增益系数 |
| **增删操作** | 添加新技能、删除不需要的技能 |

修改后一键保存，即时生效。再也不用面对 TOML 文件手动改 JSON 了。

### 🌐 配置分享论坛

内置论坛面板，连接社区数据：

- **分类浏览**：按心法分类浏览其他玩家上传的心法数据
- **一键下载**：感兴趣的数据直接下载到本地
- **已下载管理**：已下载文件绿色标识，支持一键删除
- **互通有无**：上传自己的配置，与社区交流

### 🎨 界面与体验

- **薄荷/松石绿清新主题**：自绘 SVG 图标，美观与清晰兼顾
- **深色/浅色主题**：一键切换，跟随系统或个人偏好
- **四页面导航**：计算 / 论坛 / 排轴器 / 技能编辑，侧边栏快速切换，页面状态保持
- **骨架屏加载**：计算过程中优雅动画替代空白等待
- **Toast 通知**：操作结果实时反馈
- **键盘快捷键**：ESC 关闭侧栏

---

## 📦 本次更新 (v2.2.0-beta.2)

> v2.2.0-beta.2 于 2026-11-17 发布：战斗时序引擎、配装驱动驾驶台、逐职业属性换算与全量穷举配装调优上线。
> 详细公告见 [`docs/announcements/v2.2.0-beta.2.md`](docs/announcements/v2.2.0-beta.2.md)。

- **战斗时序引擎**（#92 / #97）—— 加速（16 帧/秒量化、25% 封顶）、GCD / 读条 / 引导、CD 与充能、
  形态切换、秘籍 / 奇穴替换映射、DOT 施加快照全部数据化建模，伤害事件进入真实时间轴，
  配套数据在 `data/{门派}/combat.toml`
- **配装驱动驾驶台**（#91 / #95 / #96 / #107）—— 12 个部位卡片平铺、随改随算（125ms 防抖）、
  钉住基准 + 差值对比、配装 / 连招草稿 / 结果基准全局持久化，手动属性降级为模式切换
- **逐职业属性换算**（#100 / #98）—— 裸装基础值 + 装备模板 → 逐职业 TOML 规则 → 玩家属性，
  全链路可追溯；旧手填配装打开时提示并一键切换，避免静默少算
- **配装调优：全量穷举 × GPU/CPU 双后端**（#94）—— 新 crate `jpcg_compute`：CPU AVX-512 16 路 +
  wgpu GPU 适配器批量跑 50k 蒙特卡洛（同 seed 计数逐候选一致，Metal 已对拍）；
  升级档空间全量遍历（莫问 2^12 = 4096 套，`complete = true` 保证空间内最优）；
  前端「平台」下拉 + 「停止」按钮；默认竞技场四件套 + 最低加速 928；
  击杀率统一固定种子，手调与调优结果可直接比较；穷举请求可导出至 `gear-opt` CLI 工作站跑批
- **数值修正** —— 11-12 技改「洞天」伤害 −5%（4851→4608）；变宫 / 变徵正确继承基础技能秘籍；
  测量窗口改「动作归属 + 显式边界」，总伤 / DPS / 击杀曲线 / 伤害日志同一口径
- ⚠️ **旧 130 级配置文件不兼容新特性**；旧计算器引擎保留切换入口至 v2.3 后将逐步删除，
  v2.1 单独开源提供下载但不再维护

---

## 📦 往期版本记录（v2.1.0，2026-10-13）

> v2.1.0 于 2026-10-13 发布：三平台产物、通道更新包（tgz + sha256）与模块 dll 同步上线。

- **数值体系升级：数值集外置** —— 换算常数抽成 `data/values/` 值集，界面可切换
  「体验服·苍生铸世一测 / 正式服·130级」；系数按值集自动 seed，手动改过的系数不被覆盖；
  值集随数据通道下发，数据热更新后前端自动刷新，core / combo 动态库按快照 mtime 自动热加载
- **更新链路全自动** —— 打 tag 后 release.yml 产出三平台产物，package job 经 deploy-gen
  生成服务器通道布局并打包 `jpcg-<channel>-<tag>.tgz`（含 `.sha256`）随 GitHub Release 发布；
  客户端修复更新检查/执行无界等待（统一 60s 超时）、应用更新判定改用二进制版本、
  Tauri v2 下 `window.confirm` 失效导致的更新确认问题
- **macOS 全面切 Apple Silicon** —— 修正产物架构错标（原误标 x86_64/darwin），
  统一产出原生 aarch64 二进制与 `macos` 清单字段
- **数据读写一致性修复** —— 统一数据根（更新落盘位置 = 运行期读取位置）；
  保存配置不再重置 buff/系数；数据更新后值集快照与系数保持一致
- **发布工程质量** —— release.sh 支持独立版本（jpcg_const / jpcg_updater）且 prep 分支
  不再与 `release` 冲突；release.yml 的 Windows runner 缺口 `shell: bash` 已补；
  Release 产物改用 `tauri build` 嵌入前端，修复裸 cargo 产物白屏

---

## 📦 往期版本记录（v2.1.0-beta.1，2026-09-04）

> 以下为 v2.1.0 开发期至首个公测（v2.1.0-beta.1，2026-09-04）引入的能力，
> 现已随 v2.1.0 稳定版发布；完整记录见 CHANGELOG `[2.1.0-beta.1]` 段。

```diff
+ 🎯 全新连招引擎 jpcg_combo —— 蒙特卡洛击杀率 + hp 步进追加真伤
+ 🐛 修复排轴器 dot 只算单跳 / 追加真伤语义两处 bug
+ ❤️ 目标最大/当前血量输入 —— 驱动追加真伤斩杀结算
+ ✏️ 技能编辑器 / 论坛 / 击杀曲线 / 预设管理与数据版本管理
```

### 连招引擎全面重建（jpcg_combo）
- 击杀率从正态近似升级为**蒙特卡洛模拟**（50,000 路径），dot 逐跳独立会心
- 追加真伤修正为语义 A：`已损失 = 最大血量 − 结算后剩余`，随损失实时递增结算
- 新引擎独立 dll（`libjpcg_combo`），与 core 分离，双构建模式（static 直调 / dynamic dlopen）

### 排轴器新增目标血量输入
目标设定支持「目标最大血量 / 当前血量」，未填时回退 `target_hp` 满血模型。

### ✏️ 技能编辑器
应用内直接查看和编辑心法技能数据。支持添加/删除技能、修改心法倍率与版本信息，所有字段可视可编辑，修改后一键保存。告别手动修改 TOML 配置文件。

### 🌐 论坛体验升级
- 已下载文件显示绿色"已下载"标签，一眼识别
- 支持一键删除已下载文件，释放本地空间
- 下载/删除后自动刷新列表

### 📊 连招系统
- **击杀概率曲线**：蒙特卡洛模拟（50,000 路径），配每步伤害柱状图 / 预设管理

### 🎯 动态职业列表
自动识别 `data/{门派}/shuxing.toml`（并兼容旧 `data/shuxing/`），下拉菜单显示心法名称及版本信息，无需手动配置。

### 📋 配装导入/导出
支持导出当前配置为 TOML 文件，方便保存和分享；也支持导入外部配置。

### 📁 数据版本管理
心法数据引入 `[version]` 节（等级、赛季、修改日期），支持多版本数据共存，新旧赛季一目了然。

---

## 🗓️ 未来计划

```rust
// 2026 后续开发路线
pub enum Roadmap {
    /// 正式稳定版本发布 — 已完成（v2.1.0，2026-10-13）
    StableReleaseDone,
    /// 属性微分分析 (AutoDiff) — 已实现（compute_derivatives + 边际收益展示）
    AttributeAutoDiffDone,
    /// 智能配装器 — 基于约束搜索的最优方案推荐
    /// 输入预算/品级/套装条件，自动输出最优属性配比
    /// — 已实现（v2.2：有界优化 + 全量穷举调优，GPU/CPU 批量 MC）
    SmartGearOptimizerDone,
    /// 论坛用户系统 + 评论互动
    ForumCommunity,
    /// 更多可视化分析工具（属性收益曲线、装备对比等）
    AdvancedVisualization,
}
```

- ~~**正式稳定版本发布**~~（已完成：v2.1.0，2026-10-13）
- **更多心法数据持续更新**，覆盖全部门派
- ~~**智能配装器**~~（已实现：v2.2 配装调优 —— 有界优化 + 升级档全量穷举，
  CPU AVX-512 / wgpu GPU 双后端批量精确 MC，穷举请求可导出 CLI 跑批）
- **论坛系统**：用户账号、评论互动、配置评分
- **安装包**：GPUI 版 macOS `.pkg`（含运行数据）/ Windows NSIS 安装器（单文件夹 + 可选桌面快捷方式）/ Linux 从源码自行编译

---

## 🔧 编译与运行

> 源码编译需要 Rust ≥ 1.85（rustup 稳定工具链）与 Python 3.9+。
> Linux 还需 GPUI 的 X11/Wayland、字体与 Vulkan 系统依赖：
> `sudo apt-get install -y build-essential pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1`。
> Windows 打包额外需要 Git Bash、GNU make 与 NSIS 3（`choco install make nsis`）；
> macOS 打包使用系统自带的 `codesign`、`pkgbuild` 与 `productbuild`。

### 一键构建（GPUI）

```sh
make build             # release 编译 jpcg_gpui、jpcg_engine 与 jpcg_updater → target/release/
make stage-data        # 只整理运行数据 → dist/data/
make data-manifest     # 生成 dist/data_manifest.toml（基于 dist/data，含 SHA256）
make package           # 当前平台打包：macOS .pkg / Windows setup.exe / Linux .tar.gz
make verify-package    # 校验数据清单与平台产物
make check-all         # fmt + clippy + 测试 + 动态回归 + 当前平台打包 + 校验
make clean             # 删除 dist/，不删 target/
make help              # 全部目标与可覆盖变量
```

默认 `BUILD=release`（`BUILD=debug` 可切换调试构建），`DIST_DIR=dist`。
`package` 在当前主机按平台自动选择目标，不提供交叉编译；Windows 和 macOS 共用 `.github/workflows/installers.yml` 打包校验，Linux CI 保留源码构建与测试。

**产物与安装方式**

| 平台 | 文件 | 内容 / 安装 |
|------|------|-------------|
| macOS | `dist/JPCG-<version>-macos-<arch>.pkg` | `莫问PVP计算器.app` 安装到 `/Applications`；`Contents/MacOS/{jpcg_gpui,jpcg_updater,libjpcg_engine.dylib}` 与 `Contents/Resources/data` 一并安装 |
| Windows | `dist/JPCG-<version>-windows-<arch>-setup.exe` | NSIS，每用户安装到 `%LOCALAPPDATA%\Programs\JPCG` 文件夹（`jpcg_gpui.exe`、`jpcg_updater.exe`、`jpcg_engine.dll`、`data/`）；安装向导**最后完成页**提供默认不勾选的“在桌面创建莫问PVP计算器快捷方式” |
| Linux | 源码 | 安装上述依赖后，在源码根目录执行 `make build`，再运行 `JPCG_DATA_DIR="$PWD/data" ./target/release/jpcg_gpui`。 |
| 数据 | `dist/data/`、`dist/data_manifest.toml` | 仅 `data/values/` 与 `data/<职业>/` 运行数据；不包含 `_template`、`skill-shots`、`raw-src`、`AGENTS.md` 等非运行内容 |

macOS 默认对 `.app` 做 ad-hoc 签名，正式分发时可用 `MACOS_CODESIGN_IDENTITY`、`MACOS_PKG_SIGN_IDENTITY` 指定签名身份。
Windows 安装器的构建与结构校验由 CI 覆盖，尚未在真实 Windows 上完成交互式安装验证。

### 开发运行

```sh
cargo run --locked -p jpcg_gpui      # 开发模式，内嵌统一引擎
make test-engine                     # 构建并实际加载动态库，验证排轴与联合搜索
cargo test --locked -p jpcg_gpui
cargo test --locked --workspace --exclude jpcg_app
cargo test --locked -p jpcg_core -- golden
```

通过 `make build` 或 `make package` 构建的客户端启动时从主程序同目录加载 `jpcg_engine`（Windows 的 `.dll`、macOS 的 `.dylib`、Linux 的 `.so`），请保留目录结构。库缺失或 ABI 不匹配时启动失败。当前计算库随安装包分发，尚未启用独立在线更新。

GPUI 前端 © 2026 悬解工场 Nefinita。应用「莫问PVP计算器」（powered by jpcg）位于 `examples/jpcg_gpui/`。旧的 `examples/jpcg_app/` Tauri / React 应用仍保留作对照，但不参与 GPUI 打包；`make test` 与 CI 的 Rust 检查均排除 `jpcg_app`。

### 无方计算器（第一版）

`examples/jpcg_wufang/` 复用同一套 GPUI 组件，使用仓库内的无方技能数据与手动角色面板；不参与当前安装包发布。

运行 `cargo run --locked -p jpcg_wufang`。第一版只开放伤害计算：手动输入最终攻击力和会心/会效/破防/加速等级，结果按基础技能和逆乱每层推导条目展示；目标属性卡片可填入角色自身防御或木桩目标。36 个奇穴与 32 张秘籍已登记，逆乱每层伤害已作为推导辅助条目加入，但奇穴/秘籍机制、逆乱完整叠层、紫叶沉疴/中和、配装与连招尚未接入，不能视为完整战斗模拟；详情见 [examples/jpcg_wufang/README.md](examples/jpcg_wufang/README.md)。

### 发布与许可

推送与工作区版本一致的 `v*` 标签后，GitHub Actions 构建并校验 Windows x86_64 的 NSIS 安装器和 macOS Apple Silicon 的 PKG。两个安装包均通过后，`release.yml` 将它们上传到同一个 GitHub Release。带预发布后缀的版本标记为预发布。Linux 用户下载对应标签源码自行编译。

GPUI 发布流程不生成旧 Tauri 更新服务器的通道包。独立更新器随安装包分发，在线更新服务器尚未接入 GPUI 发布流程。

GPUI 前端代码沿用仓库的 [GPL-3.0 许可](LICENSE)。工作室署名限于其享有版权的原创前端部分，其他贡献者和第三方仍保有各自权利。代码许可不授予以工作室名义发布官方版本或声称获得工作室背书的权利。

### 常用开发命令

```sh
# 连招引擎 / 核心引擎单测
cargo test -p jpcg_combo -p jpcg_core

# Python FFI 调用演示（JPCG_DATA_DIR 指向数据根，兼容旧 shuxing/）
JPCG_DATA_DIR=./data python3 examples/python_demo/jpcg_demo.py

# 论坛服务（配置分享，端口 8080）
cargo run -p forum
```

### Workspace 结构速览

```
crates/jpcg_api/      纯 DTO 类型契约（serde，跨端单一来源）
crates/jpcg_core/     核心计算引擎 + host JSON 层 + FFI（句柄 + JSON 协议）
crates/jpcg_combo/    连招引擎（依赖 core；cdylib+rlib 双产物）
crates/jpcg_gear/     配装契约/模板合成/有界搜索/全量穷举调优 + host/ffi（cdylib）
crates/jpcg_compute/  批量 MC 计算后端（CPU AVX-512 / wgpu GPU 枚举与批量执行）
crates/jpcg_update/   App / 数据 / 模块(dll) 自动更新（nefinita-ai.com）
crates/jpcg_updater/  独立更新器（替换主程序并重启）
crates/jpcg_const/    药品/食物/等级常量（独立版本 130.3.{日期}，编译期由 preset TOML 固化）
crates/jpcg_engine/   单一动态计算库，统一单技能、排轴、配装和穷举入口
crates/jpcg_mowen/    莫问技能时序、器形、曲风及施放行为
examples/jpcg_gpui/   GPUI 桌面应用（当前打包对象；同时作为独立入口复用的组件库）
examples/jpcg_wufang/ 无方独立入口（第一版手动面板 + 基础技能伤害）
examples/jpcg_app/    旧 Tauri v2 桌面应用（React 19 + TypeScript + Vite，保留对照）
data/{门派}/          单职业技能 shuxing.toml、时序 combat.toml 与 gear/ 配装目录
data/_template/       技能与时序结构模板，不参与职业列表
data/values/          数值集清单 index.toml + 各值集快照（换算常数，运行期可选）
server_tools/         manifest-gen（清单）/ deploy-gen（发布通道布局）/ forum（论坛）/ json-to-toml（技能数据转换）/ skill-shots（截图 OCR）
```

---

## 📁 配置文件示例

心法数据以 TOML 格式存储，结构清晰易懂：

```toml
# data/mowen/shuxing.toml — 莫问 130级第3赛季
[xinfa]
xinfa_name = "莫问"
xinfa_nom = "根骨"
atk_up = 1.96
pofang_up = 2.0
huixin_up = 0.0

[version]
level = 130
season = 3
modified = 20260602

[[skill]]
skill_name = "宫"
base_damage1 = 160
base_damage2 = 200
atk_xishu = 2.609375
```

---

## 🙏 致谢

- 感谢所有参与测试、反馈问题的江湖侠士
- 感谢社区提供的宝贵建议与数据支持

> 💬 问题反馈 / 建议请通过发布页面提交
>
> 🗡️ **剑起江湖，算无遗策** —— JPCG 与你一起，精进每一分输出！
