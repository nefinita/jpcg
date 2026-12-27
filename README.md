# JPCG - 剑网3 PVP 伤害计算器

> **精确计算每一发伤害，科学规划连招，轻松掌握击杀线。**
>
> **当前分支**　v2.2.0-beta.2 评审候选 · Tauri 多门派应用
>
> **已发布公测版**　[v2.2.0-beta.1](https://github.com/nefinita/jpcg/releases/tag/v2.2.0-beta.1)（截至 2026-12-27）
>
> **适用平台**: Windows / macOS / Linux

---

## 📖 工具简介

JPCG 是一款专为剑网3 PVP 玩家打造的桌面端伤害计算工具。从面板属性录入、目标防御设定、阵眼奇穴增益，到全技能伤害计算、连招击杀概率分析、技能数据编辑，覆盖 PVP 伤害计算的完整链路。

与网页版计算器不同，JPCG 采用桌面原生应用架构，数据本地保存，切换页面不丢失，离线可用，毫秒级响应。客户端保留多心法选择和导入功能。

**官方只维护莫问。** 欢迎其他心法的开发者向本仓库提交职业前端。社区开发者 [q631666273](https://github.com/q631666273) 提交的[无方前端 #172](https://github.com/nefinita/jpcg/pull/172)面向 v2.3 实验分支，未包含在 v2.2 候选包中。

- 开发独立前端请参考[社区前端贡献指南](CONTRIBUTING.md#社区职业前端)。
- 在 v2.2 中接入自有数据请参考[心法接入与接口文档](docs/profession-development.md)和[AI 提示词](docs/profession-ai-prompts.md)。旧版 130 级数据不能直接用于 50 级计算。

---

## 🚀 核心功能

### 📊 多心法 PVP 伤害模拟

完整实现从属性输入到伤害输出的全链路计算：

| 模块 | 输入项 | 说明 |
|------|--------|------|
| **面板属性** | 基础属性、基础攻击、会心等级、会心效果、破防等级、武器伤害 | 裸面板数据 |
| **目标设定** | 外功防御、内功防御、御劲等级、化劲等级、减伤比例、目标血量、目标最大/当前血量 | 模拟竞技场目标（最大/当前血量驱动追加真伤与击杀线） |
| **阵眼增益** | 基础攻击% / 会心% / 会效% / 破防% / 无视防御% / 伤害提升% | 6 项增益自由调节 |
| **系数设置** | 破防系数 / 会心系数 / 会效系数 / 化劲系数 / 防御系数 / PVP 全局减伤 | 默认填充公式常量，支持深度调参 |

- **数值集（值集）切换**：默认换算常数抽成 `data/values/` 值集（默认「正式服·50级」，另有「正式服·130级」），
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

## 📦 v2.2 功能预览（beta.2 尚未发布）

> 以下内容概述 v2.2 开发进展，部分功能已随 beta.1 发布。详见公告草稿 [`docs/announcements/v2.2.0-beta.2.md`](docs/announcements/v2.2.0-beta.2.md)。

- **战斗时序引擎**（#92 / #97）—— 加速（16 帧/秒量化、25% 封顶）、GCD / 读条 / 引导、CD 与充能、
  形态切换、秘籍 / 奇穴替换映射、DOT 施加快照全部数据化建模，伤害事件进入真实时间轴，
  配套数据在 `data/{门派}/combat.toml`
- **配装驱动驾驶台**（#91 / #95 / #96 / #107）—— 12 个部位卡片平铺、随改随算（125ms 防抖）、
  钉住基准 + 差值对比、配装 / 连招草稿 / 结果基准全局持久化，手动属性降级为模式切换
- **逐职业属性换算**（#100 / #98）—— 裸装基础值 + 装备模板 → 逐职业 TOML 规则 → 玩家属性，
  全链路可追溯；旧手填配装打开时提示并一键切换，避免静默少算
- **配装调优：全量穷举 × GPU/CPU 双后端**（#94）—— 新 crate `jpcg_compute`：CPU AVX-512 16 路 +
  wgpu GPU 适配器批量跑 50k 蒙特卡洛（同 seed 计数逐候选一致，Metal 已对拍）；
  莫问升级档示例共 2^12 = 4096 套。仅当 `complete = true` 且 `stop_reason = "exhausted"` 时，才完成了所选空间的遍历；
  前端「平台」下拉 + 「停止」按钮；默认竞技场四件套 + 最低加速 928；
  固定种子便于比较同一样本下的击杀率估计，结果仍有抽样误差；穷举请求可导出至 `gear-opt` CLI 工作站跑批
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
- **心法扩展**　维护莫问数据、通用接口和自研心法示例
- ~~**智能配装器**~~（已实现：v2.2 配装调优 —— 有界优化 + 升级档全量穷举，
  CPU AVX-512 / wgpu GPU 双后端批量精确 MC，穷举请求可导出 CLI 跑批）
- **论坛系统**：用户账号、评论互动、配置评分
- **安装包**：Windows（.msi）/ macOS（.dmg）安装包

---

## 🔧 编译与运行

> 源码编译需要 Rust ≥ 1.85（rustup 默认 toolchain）、Node.js `^22.22.2 || ^24.15.0 || >=26.0.0`（前端工具链要求，CI 使用 Node 22），以及 Tauri CLI（`cargo install tauri-cli --locked`）。
> Windows / macOS / Linux 三平台均可构建。

### 一键构建（推荐）

```sh
make setup        # 安装前端依赖（npm ci；npm 缓存默认工作区 .cache/npm）
make frontend     # 前端构建（tsc + vite build → dist/，Tauri 嵌入前置）
make updater      # 编译 jpcg_updater 并复制为 Tauri externalBin（host-triple 后缀）
make all          # setup → frontend → updater → modules-dir（dynamic app + 5 模块 dll）→ build-static
                  # 结束后：jpcg_app = static；jpcg_app-dynamic = dynamic 变体
make check-all    # fmt + clippy + 模块库 + 双模式构建 + 全量测试 + 前端测试/构建

# 默认即 release，产物位于 target/release/bundle/：make all
# 显式调试构建：make all BUILD=debug
```

> 顺序要点：前端 `dist/` 与 updater sidecar（externalBin）都在**编译 app 阶段**被 tauri-build 校验/嵌入，
> 故两者必须先于任何 app 编译（`make all` 与 `build-static`/`build-dynamic`/`clippy`/`test` 均已通过
> `APP_BUILD_DEPS` 排好序，`make build-*` 单独跑也不会缺文件；`scripts/check-make-order.sh` 在 CI 中守卫该顺序）。
> `build-static` / `build-dynamic` 统一执行 `cargo tauri build`，会运行前端构建并生成 `target/<build>/bundle/`
> 下的平台 app／安装包，不再以裸 `cargo build` 代替完整 Tauri 打包。
> static/dynamic 编译产物同名 `target/<build>/jpcg_app`，`modules-dir` 会先把 dynamic 产物另存为
> `jpcg_app-dynamic`，最后 `build-static` 落地默认 `jpcg_app`（static），两种产物同时保留。
> npm 缓存默认写工作区 `.cache/npm`，可用 `NPM_CACHE=/path` 覆盖。

### 快速开始

```sh
cargo build                 # 构建全部 workspace 成员（含 Tauri 应用）
cargo test --workspace      # 全量测试（含金标准回归）
```

### 前端与桌面应用（Tauri v2）

```sh
# 首次：安装前端依赖
cd examples/jpcg_app
npm install

# 方式一：仅前端 Vite dev server（端口 1420）
npm run dev

# 方式二：完整 Tauri 开发模式（Rust + 前端热重载）
npx tauri dev

# 前端构建（产物输出到 dist/）
npm run build
```

### 双构建模式（应用 ↔ 引擎库）

应用与 `jpcg_core` / `jpcg_combo` 引擎存在两种链接方式：

| 模式 | 命令 | 说明 |
|------|------|------|
| **static**（默认） | `cargo build-app-static` / `make build-static` | 编译期静态链接引擎，调试最直接 |
| **dynamic** | `cargo build-app-dynamic` / `make build-dynamic` | 运行时 dlopen `libjpcg_core`，更新只需替换 dll |
| **模块 dll** | `cargo build-modules` / `make build-modules` | 构建五个 cdylib：core / combo / gear / update / const |
| **模块目录** | `make modules-dir` | 构建 dynamic app + 5 个模块 dll，复制到 `target/<build>/modules/`（ffi_bridge 动态加载首选目录，优先于 exe 同目录），并把 dynamic app 另存为 `jpcg_app-dynamic` |

### 打包发布

```sh
# 完整 Tauri 打包：自动准备前端与 updater，生成 app／安装包
make build-static BUILD=release

# 动态模式；产物均在 target/release/bundle/
make build-dynamic BUILD=release
```

### 更新发布（自动链路）

面向 beta 和 release 的准备分支 PR 只生成验收附件。通过评审和实机验收后，发布工作流由版本标签触发。更新服务器独立运行，部署状态需另行核实。

```
推 tag vX.Y.Z(-beta.n)
  └─ release.yml
       ├─ 三平台构建 → 资产上传 GitHub Release
       └─ package job：deploy-gen 生成通道布局
            → jpcg-<channel>-<tag>.tgz + .sha256 上传同一 Release
GitHub Release webhook
  └─ 更新服务器（独立私有服务，不随本仓库发布）
       验签 → 拉取 tgz → sha256 校验 → 原子切换（beta 覆写 / stable 保留 3 版）
```

相关工具：`server_tools/deploy-gen`（布局编排）、`scripts/release.sh`（三分支发布）、
`scripts/sync-version.sh`（版本同步）；服务器文件结构见 `server_manifest.md`。

### 完整校验

```sh
make check-all      # fmt + clippy + 模块库 + 双模式构建 + 全量测试 + 前端测试/构建 全绿检查
```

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
examples/jpcg_app/    Tauri v2 桌面应用（React 19 + TypeScript + Vite）
data/{门派}/          单职业技能 shuxing.toml、时序 combat.toml 与 gear/ 配装目录
data/_template/       技能与时序结构模板，不参与职业列表
data/values/          数值集清单 index.toml + 各值集快照（换算常数，运行期可选）
server_tools/         manifest-gen（清单）/ deploy-gen（发布通道布局）/ forum（论坛）/ json-to-toml（技能数据转换）
```

---

## 📁 自研心法

1. 跟随[接入指南](docs/profession-development.md)在独立数据目录跑通[合成技能](docs/examples/community/demo/shuxing.toml)与[排轴示例](docs/examples/community/demo/combat.toml)。
2. 用[AI 提示词](docs/profession-ai-prompts.md)整理自己的实测资料、生成目录并复核数值。
3. 使用[检查程序](crates/jpcg_combo/examples/check_profession.rs)验证值集等级、单技能计算和排轴。示例数据只用于接入测试，不随客户端分发。

---

## 🙏 致谢

- 感谢所有参与测试、反馈问题的江湖侠士
- 感谢社区提供的宝贵建议与数据支持

> 💬 问题反馈 / 建议请通过发布页面提交
>
> 🗡️ **剑起江湖，算无遗策** —— JPCG 与你一起，精进每一分输出！
