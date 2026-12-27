# ============================================================================
# JPCG（GPUI）构建与打包
#
# 常用：
#   make build              编译 release 的 jpcg_mowen、jpcg_engine 与 jpcg_updater
#   make package            当前平台安装包（macOS .pkg / Windows setup.exe / Linux tar.gz）
#   make verify-package     校验 dist/ 中的数据清单与平台安装包
#   make check-all          fmt + clippy + 测试 + 当前平台打包与校验
#   make help               查看全部目标
#
# 产物在 $(DIST_DIR)（可用 make DIST_DIR=dist 覆盖）：
#   dist/data/                                  只含运行数据（无 _template/截图/原始资料）
#   dist/data_manifest.toml                     manifest-gen 基于 dist/data 生成
#   dist/JPCG-<version>-macos-<arch>.pkg         莫问PVP计算器.app（Contents/Resources/data）安装到 /Applications
#   dist/JPCG-<version>-windows-<arch>-setup.exe NSIS 安装到一个文件夹；完成页可选桌面快捷方式
#   dist/JPCG-<version>-linux-<arch>.tar.gz     便携目录，仅编译打包，不做安装器
#
# 可用变量：BUILD=release|debug、CARGO_JOBS=N、DIST_DIR=路径、ARCH=架构、
#   MACOS_CODESIGN_IDENTITY（默认 '-' ad-hoc；留空跳过签名）、
#   MACOS_PKG_SIGN_IDENTITY、MAKENSIS、PYTHON。
# 详细发布说明见 README.md 的「编译与运行」章节。
# ============================================================================

.DEFAULT_GOAL := help

CARGO ?= cargo
BUILD ?= release
DIST_DIR ?= dist

ifeq ($(OS),Windows_NT)
HOST_PLATFORM := windows
ENGINE_FILE := jpcg_engine.dll
PYTHON ?= python
SHELL := bash
else
UNAME_S := $(shell uname -s)
ifeq ($(UNAME_S),Darwin)
HOST_PLATFORM := macos
ENGINE_FILE := libjpcg_engine.dylib
else ifeq ($(UNAME_S),Linux)
HOST_PLATFORM := linux
ENGINE_FILE := libjpcg_engine.so
else
$(error 不支持的主机平台 '$(UNAME_S)'；仅支持 macOS、Linux 与 Windows Git Bash)
endif
PYTHON ?= python3
endif

ifeq ($(BUILD),release)
CARGO_PROFILE := --release
else ifeq ($(BUILD),debug)
CARGO_PROFILE :=
else
$(error BUILD 只支持 release 或 debug，收到 '$(BUILD)')
endif

CARGO_JOBS ?=
CARGO_JOBS_FLAG := $(if $(CARGO_JOBS),--jobs $(CARGO_JOBS),)
CARGO_TARGET_DIR ?= target
BIN_DIR := $(CARGO_TARGET_DIR)/$(BUILD)
STAGED_DATA := $(DIST_DIR)/data
APP_DATA := examples/jpcg_mowen/data
DATA_MANIFEST := $(DIST_DIR)/data_manifest.toml

HOST_TRIPLE := $(shell $(CARGO) -vV 2>/dev/null | sed -n 's/^host: //p')
ARCH ?= $(firstword $(subst -, ,$(HOST_TRIPLE)))
ifeq ($(strip $(ARCH)),)
$(error 无法确定架构；请传 ARCH=<aarch64|x86_64>)
endif

VERSION := $(shell $(PYTHON) scripts/package-gpui.py workspace-version 2>/dev/null)
ifeq ($(strip $(VERSION)),)
$(error 无法读取 workspace 版本：请确认 $(PYTHON) 可用且 Cargo.toml 含 [workspace.package] version)
endif

MACOS_CODESIGN_IDENTITY ?= -
MACOS_PKG_SIGN_IDENTITY ?=
MAKENSIS ?= makensis

.PHONY: help build build-gpui updater stage-data data-manifest package \
        package-macos package-linux package-windows verify-package \
        test test-dynamic fmt-check clippy check-all clean all

# 预检/通用目标内部有先后依赖，传 -j 也保持串行。
.NOTPARALLEL: check-all

# ----------------------------------------------------------------------------
# 编译
# ----------------------------------------------------------------------------

## 编译 GPUI 应用、统一计算库与独立更新器（同一 target/<build> 目录，便于一起打包）
build:
	$(CARGO) build --target-dir "$(CARGO_TARGET_DIR)" $(CARGO_PROFILE) $(CARGO_JOBS_FLAG) --locked --no-default-features -p jpcg_engine -p jpcg_mowen -p jpcg_updater

build-gpui:
	$(CARGO) build --target-dir "$(CARGO_TARGET_DIR)" $(CARGO_PROFILE) $(CARGO_JOBS_FLAG) --locked --no-default-features -p jpcg_engine -p jpcg_mowen

updater:
	$(CARGO) build --target-dir "$(CARGO_TARGET_DIR)" $(CARGO_PROFILE) $(CARGO_JOBS_FLAG) --locked -p jpcg_updater

all: build

# ----------------------------------------------------------------------------
# 运行数据：只打包 data/<profession>/ 与 data/values/，不把证据/模板打进包
# ----------------------------------------------------------------------------

stage-data:
	$(PYTHON) scripts/package-gpui.py stage-data --source "$(APP_DATA)" --output "$(STAGED_DATA)"

data-manifest: stage-data
	$(CARGO) run --quiet $(CARGO_PROFILE) --locked -p manifest-gen -- --version v$(VERSION) --data-dir "$(STAGED_DATA)" --output "$(DATA_MANIFEST)"

# ----------------------------------------------------------------------------
# 三平台打包（package 根据当前主机自动选择）。脚本会拒绝在错误平台运行。
# ----------------------------------------------------------------------------

package: package-$(HOST_PLATFORM)

package-macos: build data-manifest
	$(PYTHON) scripts/package-gpui.py package-macos --version "$(VERSION)" --arch "$(ARCH)" --bin-dir "$(BIN_DIR)" --data-dir "$(STAGED_DATA)" --dist-dir "$(DIST_DIR)" --codesign-identity "$(MACOS_CODESIGN_IDENTITY)" --pkg-sign-identity "$(MACOS_PKG_SIGN_IDENTITY)"

package-linux: build data-manifest
	$(PYTHON) scripts/package-gpui.py package-linux --version "$(VERSION)" --arch "$(ARCH)" --bin-dir "$(BIN_DIR)" --data-dir "$(STAGED_DATA)" --dist-dir "$(DIST_DIR)"

package-windows: build data-manifest
	$(PYTHON) scripts/package-gpui.py package-windows --version "$(VERSION)" --arch "$(ARCH)" --bin-dir "$(BIN_DIR)" --data-dir "$(STAGED_DATA)" --dist-dir "$(DIST_DIR)" --makensis "$(MAKENSIS)"

verify-package:
	$(PYTHON) scripts/package-gpui.py verify --platform "$(HOST_PLATFORM)" --version "$(VERSION)" --arch "$(ARCH)" --dist-dir "$(DIST_DIR)"

# ----------------------------------------------------------------------------
# 测试与检查
# ----------------------------------------------------------------------------

## 后端 + GPUI 的全 workspace 测试（排除尚未迁移的 Tauri 旧应用 jpcg_app）
test:
	# dynamic_bridge 子进程按当前 profile 从 target/ 读取配装动态库。
	$(CARGO) build --locked --target-dir target $(CARGO_PROFILE) $(CARGO_JOBS_FLAG) -p jpcg_gear
	$(CARGO) test $(CARGO_PROFILE) $(CARGO_JOBS_FLAG) --locked --workspace --exclude jpcg_app

## 双 cdylib 动态快照/gear FFI 回归（脚本固定读 target/debug，需 Python 3.11+）
test-dynamic: test-engine
	$(CARGO) build --locked --target-dir target $(CARGO_JOBS_FLAG) -p jpcg_core -p jpcg_combo -p jpcg_gear
	$(PYTHON) scripts/test-values-dynamic.py
	$(PYTHON) scripts/test-gear-dynamic.py

.PHONY: test-engine
test-engine:
	$(CARGO) build --locked --target-dir target -p jpcg_engine
	JPCG_DATA_DIR="$(CURDIR)/$(APP_DATA)" JPCG_TEST_ENGINE="$(CURDIR)/target/debug/$(ENGINE_FILE)" $(CARGO) test --locked --no-default-features -p jpcg_mowen -- bridge::tests --include-ignored

fmt-check:
	$(CARGO) fmt --all -- --check

clippy:
	$(CARGO) clippy $(CARGO_PROFILE) $(CARGO_JOBS_FLAG) --locked --workspace --exclude jpcg_app --all-targets

## 全绿：串行执行 fmt、clippy、全量测试、双 cdylib 回归、当前平台打包与校验
check-all: fmt-check clippy test test-dynamic package verify-package
	@echo '==> 全部通过（fmt / clippy / test / test-dynamic / package / verify-package）'

clean:
	$(PYTHON) scripts/package-gpui.py clean --dist-dir "$(DIST_DIR)"

# ----------------------------------------------------------------------------
# 帮助
# ----------------------------------------------------------------------------

help:
	@echo '莫问PVP计算器 · powered by jpcg 构建/打包（host=$(HOST_PLATFORM) BUILD=$(BUILD) ARCH=$(ARCH) VERSION=$(VERSION)）'
	@echo '  make build             编译 jpcg_mowen + jpcg_engine + jpcg_updater -> $(BIN_DIR)/'
	@echo '  make stage-data        整理运行数据 -> $(STAGED_DATA)/'
	@echo '  make data-manifest     stage-data 后生成 $(DATA_MANIFEST)'
	@echo '  make package           当前平台打包（macos=pkg / windows=setup.exe / linux=tar.gz）'
	@echo '  make package-macos     macOS 莫问PVP计算器.app + .pkg（安装到 /Applications）'
	@echo '  make package-windows   Windows NSIS 安装到一个文件夹（完成页可选桌面快捷方式）'
	@echo '  make package-linux     Linux 便携 tar.gz（不做安装器）'
	@echo '  make verify-package    校验 data_manifest 与当前平台安装包'
	@echo '  make test              cargo test --workspace --exclude jpcg_app'
	@echo '  make test-engine       实际加载计算库，验证莫问排轴、取消和联合穷举'
	@echo '  make test-dynamic      统一计算库 + 数值快照 + gear FFI 回归'
	@echo '  make fmt-check         rustfmt 检查'
	@echo '  make clippy            clippy（workspace 排除 jpcg_app）'
	@echo '  make check-all         fmt + clippy + test + test-dynamic + package + verify'
	@echo '  make clean             删除 $(DIST_DIR)/（不删 target/）'
	@echo '  变量：BUILD=release|debug CARGO_JOBS=N DIST_DIR=dist ARCH=<...>'
	@echo '       MACOS_CODESIGN_IDENTITY=- MACOS_PKG_SIGN_IDENTITY= MAKENSIS=makensis PYTHON=python3'
