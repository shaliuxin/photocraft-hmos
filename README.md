# PhotoCraft（HarmonyOS 移植工程）

把 [PhotoCraft](https://github.com/storytold/photocraft) —— 纯 Rust 编写的开源分层图像编辑器（图层 / 蒙版 / 文字 / 画笔 / PSD）——移植到 **HarmonyOS**，产出可在真机安装运行的 DevEco Studio 工程与 `.hap`。

- **上游**：`storytold/photocraft`，对齐 tag `v0.23.1`（2026-11-12 发布的正式版），其 `[workspace.package] version` 为 `0.23.1`
- **方法**：以姊妹工程 `wordcraft-hmos` / `gridcraft-hmos` 的三层架构为蓝本；**不整份分叉上游**，而是「纯净上游子树 + 5 个按序号管理的补丁」，所有鸿蒙专属代码都在独立的 `native/rust` 适配层 workspace 与 `entry/`（ArkTS）侧。上游升级走三方合并重放补丁，详见 [`patches/README.md`](./patches/README.md)
- **当前状态**：全链路已在 HarmonyOS 真机（设备 `46G0225429001073`）与 API 20 平板模拟器安装运行通过：双 ABI Rust `.a` → CMake 链接 → ArkTS → HAP 签名打包 → 真机安装启动；wgpu **GLES/EGL** 直接把 egui 画在鸿蒙 `NativeWindow` 上，上游 GPU 文档画布合成器与 UI 共享设备
- **应用名与版本**：显示名 **`PhotoCraft`**（不带平台后缀）；`versionName = 0.23.1`、`versionCode = 230100`（按 `0×10000 + 23×100 + 1` 机械映射，跟随上游）
- **专属包名**：`io.github.shaliuxin.photocraft.hmos`，不复用任何其它 craft 项目或上游的 bundleName / 签名 profile

> 一句话定位：PhotoCraft 原本跑在桌面 / Web；本工程通过 **ArkTS → C++ N-API → Rust 适配层** 三层桥接，用 wgpu 的 GLES 后端把原版编辑器直接画在鸿蒙 `NativeWindow` 上，不经 eframe / winit。

![PhotoCraft 真机主界面](./docs/screenshots/home.jpg)

---

## 目录

- [功能与状态](#功能与状态)
- [架构（三层）](#架构三层)
- [关键适配点](#关键适配点)
- [目录结构](#目录结构)
- [环境要求](#环境要求)
- [构建与安装](#构建与安装)
- [签名说明](#签名说明)
- [中文输入法（IME）](#中文输入法ime)
- [已知限制](#已知限制)
- [许可与上游](#许可与上游)
- [移植必查项](#移植必查项)

---

## 功能与状态

如实区分「已验证」与「首版限制」。完整验证矩阵见 [`NATIVE_TEST_REPORT.md`](./NATIVE_TEST_REPORT.md) 与 [`TEST_REPORT.md`](./TEST_REPORT.md)。

| 能力 | 状态 | 说明 |
| --- | --- | --- |
| Rust 双 ABI 静态库 | ✅ 已验证 | `arm64-v8a` + `x86_64` 默认双目标编译通过；HAP ELF 架构经 `verify_native.py` 核对 |
| CMake 链接 `libphotocraft.so` | ✅ 已验证 | 双 ABI 链接通过；原生依赖树无 `eframe` / `winit` / `rfd` / `glutin` |
| HAP 打包 + 签名 | ✅ 已验证 | hvigor `assembleHap` 产出 `entry-default-signed.hap`，双 ABI + 无 HTML/JS/WASM 检查通过 |
| 真机安装运行 | ✅ 已验证 | `46G0225429001073` 安装启动；API 20 模拟器 2880×1920 中文深色主题完整上屏 |
| 完整编辑器界面 | ✅ 已验证 | 欢迎页、新建文档、图层面板、菜单、工具栏、状态栏均正常 |
| 新建 / 图层 / 绘制 / 撤销重做 | ✅ 已验证 | Ctrl+N 新建 1920×1080；触摸画笔、新增图层、Ctrl+Z / Ctrl+Shift+Z 上屏 |
| PSD 保存与重开 | ✅ 已验证 | Save As 走系统选择器写 PSD，系统 URI 读取重开后两层与笔迹保留 |
| PNG 导出与重开 | ✅ 已验证 | Quick Export 写 PNG，重开后单层、两条笔迹与 PSD 一致 |
| 系统保存取消 | ✅ 已验证 | 取消后星号、图层与笔迹保留，不提前退出 |
| 关窗未保存确认 | ✅ 已验证 | Ctrl+Q / 窗口 X 触发原有未保存确认；Save→取消选择器不退出，Save→写盘完成后才关闭 |
| 触摸 / 多指缩放 / 手写笔 | ✅ 已验证 | 触点 ID 与 egui 相位保留；笔压 / 倾斜 / 橡皮擦经输入桥接；笔悬停笔尖预览；笔优先于手指 |
| 中文输入法（连续输入） | ✅ 已验证 | 自绘画布的文本会话接入系统 IME，拼音选词、候选上屏、连续多段输入；不内置 ArkUI 文本框 |
| 大图打开（内存不足修复） | ✅ 已验证 | 6000×4000 PNG / PSD 真机打开显示 `W 6000 px / H 4000 px`，hilog 无 `not enough memory` |
| 系统色彩管理 | ✅ 已验证 | 协商 SDR Display P3，不支持回退 sRGB；窗口重建 / 尺寸变化后重新声明 |
| 系统「打开方式」回调 | ✅ 已验证 | 文件 Want 转发给当前原生编辑器，冷 / 热启动均已接线 |
| 系统打印 | ✅ 已验证 | `ohos.permission.PRINT` 已声明 |
| 可选全屏 | ✅ 已验证 | 非 2in1 设备可在 Window / View 菜单进入全屏，默认关闭 |
| x86_64 真机 / 模拟器 | ⚠️ 未验证 | 双 ABI 产物已校验，实测仅在 ARM64 模拟器与真机 |
| 系统剪贴板 / 崩溃恢复草稿 | ⚠️ 首版延后 | 依赖系统服务与 Web storage 迁移，暂未接入 |

---

## 架构（三层）

```
ArkTS (UIAbility + XComponent, libraryname:'photocraft')
   │  N-API: init / input / reply / open / openFile / replyFile / drop / dropFile / command / attach / resize / detach / frame / active / close
   ▼
C++ N-API 桥 (entry/src/main/cpp, napi module "photocraft")
   │  链接 libphotocraft.so；提供 hilog / VSync / 窗口色彩空间等系统服务
   ▼
Rust 适配层 (native/rust, staticlib "photocraft_hmos")
   │  path 依赖纯净上游子树；导出 17 个 pc_* FFI 符号
   ▼
photocraft-ui-egui + photocraft-engine + egui / egui-wgpu 0.37 + wgpu 30 (gles)
```

- **单个 Rust 工作线程**拥有编辑器、egui context、GPU 设备与渲染器；XComponent 回调把输入拷贝进 channel
- 文档画布由 **CPU 合成**；wgpu GLES/EGL 负责 UI 绘制，设备与上游 GPU 合成器共享
- GPU 故障停止原生绘制并保留当前系统合成帧；重启应用创建全新 GPU surface，详见 [`native/README.md`](./native/README.md)
- **FFI 前缀全部 `pc_`**：`pc_init / pc_input / pc_reply / pc_open / pc_open_file / pc_reply_file / pc_drop / pc_drop_file / pc_command / pc_attach / pc_resize / pc_detach / pc_frame / pc_active / pc_close / pc_win_attach / pc_win_detach / pc_win_resize`

---

## 关键适配点

| 主题 | 做法 |
| --- | --- |
| 渲染 | wgpu GLES/EGL 后端直接绘制到 `NativeWindow`；vendored `wgpu-hal-30.0.1` 提供鸿蒙所需 GLES 补丁。GPU 失败保留系统合成帧，不尝试 CPU 生产者 |
| 双 ABI | `arm64-v8a` + `x86_64`；`build_native.sh` / `verify_native.py` / `dev.sh` / `entry/build-profile.json5` 四处一致，默认一个 HAP 覆盖 ARM 设备与 x86_64 模拟器 |
| 设备形态 | `deviceTypes` 含 `phone` / `tablet` / `2in1`；ArkTS 上报形态，egui 状态栏提供可选全屏 |
| 文件打开 | ArkTS 把授权 fd 交给 `native.openFile` → Rust `file_open::duplicate(fd)` 同步复制、后台线程读取，不做整文件 ArkTS buffer；输入无固定大小上限。系统「打开方式」Want 冷 / 热启动均接线 |
| 文件保存 | `pick_save` 走系统选择器；编码用显示名判断格式，URI 留在 ArkTS 映射内，仅通过系统文件 API 访问；写入 / fsync / close 全部成功后才回报成功，取消或失败保持文档 dirty |
| 关闭确认 | egui 的 Close 命令（含 Ctrl+Q）先转成 viewport close event，让上游未保存文档守卫能否决；系统窗口 X 经 `windowWillClose` 拦截转发 `native.close()`；选择器期间关闭请求排队 |
| CJK 字体 | 使用设备自带 HarmonyOS Sans，通过宿主字体钩子注入；字体与签名材料不入库 |
| 中文界面 | 系统 locale 经 `i18n::set_host_locale` 传给上游；`text::cjk::set_ui_locale` 处理 CJK 文本 |
| 中文输入法 | 自绘画布文本会话接入系统 IME，组合 / 提交 / UTF-16 选区与删除路由到对应编辑器，focus token 拒绝过期回调；键盘避让通过缩放到可用高度实现 |
| 手写笔 / 触摸 | 笔压 / 倾斜 / 橡皮擦 / 笔身动作经 `StylusInput` 统一入口；笔悬停用 `onHoverMove`（API 15+）画笔尖预览；手掌防误触、多指缩放、触控板轴事件均已适配 |
| 系统主题 | 每帧检查 `ThemeKind::chrome_css()`，首帧或主题变化时通知 ArkTS 重绘状态栏 / 导航栏并重设页面背景 |
| 包名 / 图标 / 版本 | 专属 bundleName；版本跟随上游 workspace，由 `scripts/upstream_sync.py versions --write` 同步 |

---

## 目录结构

```
photocraft-hmos/
├─ AppScope/                  # app.json5（bundleName / 版本）、app_icon、app_name
├─ entry/src/main/
│  ├─ ets/                    # UIAbility / XComponent / 系统服务 / 文件 I/O / IME
│  ├─ cpp/                    # N-API 桥 + CMakeLists（链接 libphotocraft.so）
│  ├─ module.json5            # deviceTypes / PRINT + INTERNET 权限 / FileOpen skill
│  └─ resources/rawfile/arkdata/utd/utd.json5
├─ native/rust/               # 独立适配层 workspace（staticlib photocraft_hmos）
│  └─ src/                    # FFI / 渲染 / 输入 / IME / 字体 / 文件服务
├─ upstream/photocraft/       # 纯净上游 v0.23.1 子树（未整份分叉修改）
├─ patches/                   # 5 个按序号管理的宿主补丁（见 patches/README.md）
├─ third_party/               # vendored wgpu-hal-30.0.1 等离线构建依赖
├─ docs/native/               # 逐项真机验证记录与截图
├─ scripts/                   # dev.sh / build_native.sh / verify_native.py / upstream_sync.py 等
├─ NATIVE_TEST_REPORT.md      # 原生自绘验证记录
├─ TEST_REPORT.md             # 历史 Pad 测试记录（ArkWeb 阶段）
└─ AGENTS.md                  # 仓库内协作与构建约定
```

> **上游源码以子树形式保留在本仓库**（`upstream/photocraft/`），不是外部 path 依赖；构建不需要另外 clone 上游。补丁只记录「上游必须知道的那点事」，重放校验见 [`patches/README.md`](./patches/README.md)。

---

## 环境要求

| 项 | 版本 |
| --- | --- |
| DevEco Studio | 带 OpenHarmony SDK（API 20+）+ native llvm + hvigor；本机为 26.0.0.851 / SDK 26.0.0.105 |
| Rust | 满足上游 `rust-version`，`rustup target add aarch64-unknown-linux-ohos x86_64-unknown-linux-ohos` |
| Python / Node | 构建校验与自动化测试脚本 |
| 设备 | HarmonyOS 真机或模拟器（phone / tablet / 2in1） |

Windows 交叉编译需要无空格的 sysroot 路径；`scripts/build_native.sh` 与 `scripts/dev.sh` 已封装这些细节。本地签名配置见 `build-profile.example.json5`，实际 `build-profile.json5` 由 DevEco 自动签名回写且被 git 忽略。

---

## 构建与安装

```bash
# 1) 生成本地忽略配置（首次）
cp build-profile.example.json5 build-profile.json5
cp scripts/dev.local.env.example scripts/dev.local.env

# 2) 构建双 ABI 原生库并打 HAP
scripts/dev.sh build      # arm64-v8a + x86_64，可用 PHOTOCRAFT_ABIS / PHOTOCRAFT_NATIVE_TARGETS 覆盖

# 3) 构建并安装到当前唯一连接的设备并启动
scripts/dev.sh run

# 4) 只重启已装好的应用
scripts/dev.sh launch
```

`dev.sh run` 使用 `hdc install -r` 安装 `entry/build/default/outputs/default/entry-default-signed.hap`，再经 `hdc shell aa start` 启动。versionCode 变小导致降级拒绝时用 `hdc install -r -d` 覆盖安装并保留沙箱数据。重新部署会关闭当前窗口，请先保存文档。

想确认补丁没有改动上游行为，可跑上游单测（需要可选字体输入 craft-fonts，否则界面用例因找不到 CJK 字形 panic）：

```bash
git clone https://github.com/storytold/craft-fonts ../craft-fonts
cd upstream/photocraft
CRAFT_FONTS_DIR="$PWD/../../../craft-fonts" cargo test -p photocraft-ui-egui --lib   # 必须绝对路径
```

v0.23.1 升级闭环中，raster 单测为 **83 passed / 0 failed / 3 ignored**。`dev.sh build` 双 ABI 签名 HAP + `verify_native.py` 均通过。

---

## 签名说明

- 包名 **`io.github.shaliuxin.photocraft.hmos`** 为上架唯一标识，**上架后不可更改**；切勿借用其它 craft 工程或上游的 profile（会与该包名旧版撞车，报 `9568263 版本降级`）。
- 本机 `build-profile.json5` 由 **DevEco 自动签名**回写，`signing/` 与 `*.p7b` / `*.p12` 等材料不入库（`.gitignore` 已屏蔽）。
- 交付归档：`C:\Users\mingh\OneDrive\HAP\PhotoCraft-0.23.1.hap`（163,642,570 字节，MD5 `1fccc42c7bdfb409793f49060de03efc`）。同版本重编直接覆盖，并复核字节数 + MD5。

---

## 中文输入法（IME）

自绘画布没有 ArkUI 文本框，中文输入由宿主桥接系统 `InputMethod` 框架：打开 Help 自动聚焦搜索框，点击文本字段 / 画布文本会话时请求键盘；组合、提交、UTF-16 选区与删除都路由到对应编辑器，focus token 拒绝过期回调。键盘避让通过缩放原生 surface 让 egui 在可用高度内布局，输入文本不写入桥接日志。

> PC 多窗口 + 外接物理键盘时，系统不自动展开软键盘面板（系统「备忘录」同样只有悬浮工具栏），需点右下悬浮栏 ⌨ 展开——这是系统策略，应用侧无法强制。

---

## 已知限制

详见 [`NATIVE_TEST_REPORT.md`](./NATIVE_TEST_REPORT.md) 与 [`native/README.md`](./native/README.md)。当前明确项：

1. **系统剪贴板 / 崩溃恢复草稿** —— 跨应用剪贴板与 Web storage 迁移未接入，首版延后。
2. **大图性能验收** —— 文件打开无固定上限、内存探测已修复为 `/proc/meminfo` 的 `MemAvailable`，但「文件小、解码内存大」的完整性能预算仍待 Pad 真机验收。
3. **实体手写笔 / 触控板** —— 输入协议与回归测试已完成，实体 Pad 上的压感、倾斜、笔身手势仍待人工验收。
4. **x86_64 真机** —— 双 ABI 产物已校验，实测仅在 ARM64 设备。
5. **首版界面限制** —— 竖屏沿用横屏布局，画布 / 标签会有裁切；全屏下底部笔画可能与系统手势冲突。

---

## 许可与上游

- 上游 PhotoCraft 为 **MIT OR Apache-2.0** 双许可，本移植工程沿用同一许可：[`LICENSE-APACHE`](./LICENSE-APACHE)、[`LICENSE-MIT`](./LICENSE-MIT)。
- 上游仓库：<https://github.com/storytold/photocraft>
- 姊妹工程：<https://github.com/shaliuxin/wordcraft-hmos>、<https://github.com/shaliuxin/gridcraft-hmos>

---

## 移植必查项

### ⚠️ OHOS 平台判定与资源探测（2026-11-11 全项目强制）

OHOS triple 仍报告 `target_os = "linux"`。上游里靠 `#[cfg(target_os = "linux")]` 分派的 Linux 专属逻辑（cgroup / procfs / 内存探测 / 字体路径 / 系统目录）在鸿蒙应用沙箱里会被误用，而且编译链接全绿、只在运行时出怪错。PhotoCraft v0.22.0 曾因此把可用内存测成 `0`，所有稍大的照片都报 `not enough memory ... 0.0 GB is free`。

开工 / 每次上游升级后必做：① `grep -rn 'target_os = "linux"\|cfg(unix)' <上游>/crates` 逐个判断平台假设；② OHOS 分支只用 `#[cfg(target_env = "ohos")]`，Linux 分支加 `not(target_env = "ohos")`；③ 资源探测「测不到」返回 `UNKNOWN`，绝不返回 `Some(0)`；④ 用「文件小、解码内存大」的样本做真机前后对照验收。完整根因链、修复模板与验收手法见《craft-鸿蒙移植通用检查清单》文首 ⭐ 铁律与 §18。

> 出处（MLA）：「§18. PhotoCraft 追加经验」，*craft-鸿蒙移植通用检查清单.md*, 本地工作区 `C:/Users/mingh/WorkBuddy/2026-11-01-23-18-01/`, 11 Nov. 2026.

### ⚠️ 关窗保存确认（2026-11-11 全项目强制）

凡能编辑文档、会产生未保存状态的项目，点系统窗口 X（或返回手势）**必须**先走引擎的「是否保存」确认；未保存时静默退出属**数据丢失级缺陷**。该链路跨 ArkTS 拦截层、Rust 逻辑帧顺序、上游「允许关闭」信号三层，任一层缺失都能编译通过、正常启动，但点 X 就是不弹框。

开工 / 每次上游升级后必做：① 先 `grep` 本上游用什么表达「可以关窗」（`allow_close` / `close_requested` / `ui.status` / `CancelClose`），绝不照抄兄弟工程字段；② ArkTS 只订阅一个窗口级关窗事件并直连 `native.close(); return true;`；③ **头号根因**：Rust `tick` 必须放进 `ctx.run_ui` 的 pass 内、`ui()` 之前，否则 `ViewportEvent::Close` 当帧不可见 → 静默关窗；④ 绝不把「本帧没有 `CancelClose`」当成「无未保存」；⑤ 关窗期间强制出帧（`active || close`）；⑥ **真机三态人工验收** Save / Don't Save / Cancel，hilog 里 `RegisterListener` 只证明监听器注册，不等于修好。完整 12 项必查清单见《craft-鸿蒙移植通用检查清单》文首 ⭐ 关窗保存确认铁律、§15 / §15.1 与 §19。

> 出处（MLA）：「⭐ 关窗保存确认铁律」，*craft-鸿蒙移植通用检查清单.md*, 本地工作区 `C:/Users/mingh/WorkBuddy/2026-11-01-23-18-01/`, 10–11 Nov. 2026.
