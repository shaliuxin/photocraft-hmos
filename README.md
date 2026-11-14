# PhotoCraft For HarmonyOS

[![ArkTS](https://img.shields.io/badge/UI-ArkTS%20%2F%20ETS-blue)](https://developer.huawei.com/consumer/cn/arkts/)
[![Rust](https://img.shields.io/badge/native-Rust-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/HarmonyOS-native-blue)](https://www.harmonyos.com/)
[![License](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-black)](LICENSE)
[![Status](https://img.shields.io/badge/status-early%20alpha-yellow)](https://github.com/MXJinjing/photocraft-hmos)

**PhotoCraft For HarmonyOS** 的应用简称为 **PhotoCraft HMOS**，是面向 HarmonyOS 的分层图像编辑应用。

PhotoCraft 是一款开源图像编辑器，支持图层、蒙版、文字、画笔，以及 Photoshop 分层文件（PSD）。本仓库为其在 **HarmonyOS** 上的原生适配版本，界面与操作尽量贴近上游桌面版。

> [!NOTE]
> 本仓库为个人对 PhotoCraft 的鸿蒙适配，**与上游 PhotoCraft / ArtCraft 团队无关**，未获其官方支持或背书。当前仍是早期开发版本，功能与稳定性仍在完善中，**请谨慎用于实际生产场景**，编辑过程中请及时保存文件内容。如遇问题，欢迎通过 Issue 反馈。

完整功能与桌面版能力说明，请参阅上游项目：[storytold/photocraft](https://github.com/storytold/photocraft) · 官网介绍：[getartcraft.com/apps/photocraft](https://getartcraft.com/apps/photocraft)

---

## 鸿蒙版额外功能

相对上游桌面 / Web 版，本仓库在 HarmonyOS 上额外提供以下适配：

- **触屏优化** — 针对手指操作调整交互与手势，支持双指平移 / 缩放，更适合平板与手机
- **华为 M-Pencil 适配** — 连接手写笔后可使用压感、双击笔身和轻捏笔身；同时支持屏蔽手指输入（具体效果因机型与笔型号而异）
- **中文输入法** — 文字工具接入系统输入法，可拼音选词、候选上屏、连续多段输入；不自带任何 ArkUI 文本框，浮层与光标仍由画布自绘
- **系统色彩管理** — 协商 SDR Display P3 输出，不支持时回退到 sRGB；预览仍为 8-bit，不包含 HDR 输出

其余图层、PSD、调整、选区等能力以设备上实际表现为准；完整能力清单以上游说明为准。

---

## 运行截图

| 主界面 | 手写绘画 |
|:---:|:---:|
| ![](docs/screenshots/home.jpg) | ![](docs/screenshots/drawing.jpg) |
| 启动页与主界面 | 手写笔绘画 |

| 照片曲线调整 | 文件保存 |
|:---:|:---:|
| ![](docs/screenshots/curves.jpg) | ![](docs/screenshots/save.jpg) |
| 曲线调整层 | 系统路径选择器保存 PSD |

---

## 安装方式

目前尚未上架华为应用市场，需自行下载安装包。请根据是否具备鸿蒙开发环境，选择对应方式：

**无 DevEco / 开发者套件（普通用户）**

1. 打开本仓库的 [Releases（发布页）](https://github.com/MXJinjing/photocraft-hmos/releases)
2. 下载最新的未签名 `.hap`（文件名格式为 `photocraft-hmos-<版本>-release-unsigned.hap`）
3. 使用「小白调试助手」签名并侧载至真机（工具项目：[likuai2010/auto-installer](https://github.com/likuai2010/auto-installer)）

**已具备 HarmonyOS 开发者套件**

无需使用小白调试助手。可从源码构建后，使用套件自带的 `hdc` 直接安装到当前连接的模拟器或设备（详见下文「从本仓库源码构建」）。

**说明：**

- 发布页安装包仅含 **arm64-v8a** 架构，无法在 x86_64 模拟器上运行；该包标注为 **unsigned（未签名）**，安装至设备前须先完成签名
- 建议系统版本为 **HarmonyOS 6.0** 及以上


---

## 已知限制

当前版本仍存在以下限制，使用前请知悉：

- 仍为早期开发版本，请谨慎用于生产环境；处理大图或复杂 PSD 时可能出现性能不足或偶发卡顿，请及时保存
- 「最近打开」尚不能可靠地直接重新打开文件（需通过系统文件选择器再次选择）
- 系统剪贴板、自动恢复草稿等能力仍在完善中
- 未签名安装包无法直接安装至真机；应用市场分发尚未提供

上游桌面版的能力对照说明，见 [parity 文档](https://github.com/storytold/photocraft/blob/main/docs/roadmap.md)。

---

## 从源码构建与安装 HAP

本节说明如何从本仓库源码构建，并用开发者套件自带的 `hdc` 安装到设备。普通用户侧载 Releases 包的方式见上文「安装方式」。

### 从本仓库源码构建（已有开发者套件）

需本机已准备好 **HarmonyOS SDK**（如 DevEco Studio 自带，API 20 或更高）与可编译鸿蒙目标的 Rust 工具链。本地调试签名请在 DevEco Studio 中配置；签名材料仅保留于本机，请勿提交至仓库。

1. 克隆本仓库，进入项目目录
2. 添加鸿蒙相关 Rust 目标：

```sh
rustup target add aarch64-unknown-linux-ohos
```

3. 生成被 git 忽略的本地配置：

```sh
cp build-profile.example.json5 build-profile.json5   # 应用/模块与 SDK 版本
cp scripts/dev.local.env.example scripts/dev.local.env  # SDK、hdc、hvigorw、ohpm 路径
```

   `build-profile.json5` 里的 `compatibleSdkVersion`/`targetSdkVersion` 格式随 SDK 版本变：**API 25 及以前写 `"6.0.0(20)"` 这类三段式加括号版本，API 26 及以后写纯 `"26.0.0"`**（写错会直接报 `api version parameter is illegal` 或 `Specification Limit Violation`）。示例文件按 API 20 写，用更新 SDK 时请同步改。

4. 构建与安装（请仅连接一台模拟器或真机）：

```sh
scripts/dev.sh build    # 编译 ARM64 + x86_64 原生库，并打出 HAP
scripts/dev.sh run      # 构建后经 hdc 安装到当前唯一连接的设备并启动
scripts/dev.sh launch   # 重新启动已经装好的应用
```

默认同时构建 `arm64-v8a` 与 `x86_64`，一个 HAP 覆盖真机和模拟器；只想要快一点的本地循环时用 `PHOTOCRAFT_ABIS=arm64-v8a`。打包需要 `java` 在 PATH 上（`scripts/dev.sh` 会把 `$JAVA_HOME/bin` 前置），仅设置 `JAVA_HOME` 时 `PackageHap` 会以 `spawn java ENOENT` 失败。

`scripts/dev.sh run` 会调用 `hdc install -r` 安装本地调试签名后的 HAP（`entry/build/default/outputs/default/entry-default-signed.hap`），再通过 `hdc shell aa start` 启动应用。若已手动构建好签名包，也可自行执行：

```sh
hdc install -r entry/build/default/outputs/default/entry-default-signed.hap
hdc shell aa force-stop io.github.shaliuxin.photocraft.hmos
hdc shell aa start -a EntryAbility -b io.github.shaliuxin.photocraft.hmos
```

未配置本地调试签名时，脚本会提示先在 DevEco Studio 中完成签名配置。重新部署或执行 `launch` 会关闭当前窗口，请事先保存文档。更详细的原生适配与架构说明，见仓库内 [`native/README.md`](native/README.md)。

想确认补丁没有改动上游行为时，可以直接跑上游自己的单测（不影响构建，只是一种校验）。它需要上游的可选字体输入 craft-fonts，否则界面用例会因为找不到 CJK 字形而 panic（上游 `docs/development.md` 也是同样要求）：

```sh
git clone https://github.com/storytold/craft-fonts ../craft-fonts
cd upstream/photocraft
CRAFT_FONTS_DIR="$PWD/../../../craft-fonts" cargo test -p photocraft-ui-egui --lib   # 必须是绝对路径
```

上次实测 4,478 通过 / 0 失败 / 21 忽略。Windows 上语言探测会起一次 `reg.exe`（`crates/text/src/cjk.rs` 的 `os_locale`），被本机安全策略拦掉只会让「跟随系统语言」返回空，鸿蒙侧用的是显式 `set_host_locale`，不受影响。

---

## 原生架构与验证

PhotoCraft Rust 库通过 XComponent / NativeWindow 与 wgpu GLES/EGL 绘制 egui UI；文档画布使用 CPU 合成。HAP 包含 ARM64 原生库，上游桌面/Web 源码和完整 Git 历史随 subtree 保留。具体版本号以 `AppScope/app.json5` 与 GitHub Releases 为准。

自动显示配置文件表示应用输出空间，文档按 ICC 转换后由鸿蒙完成屏幕映射；它不代表实测面板 ICC。窗口重建、尺寸变化和 EGL surface 恢复后重新声明色彩空间。

鸿蒙帮助菜单保留指向此 fork 的 GitHub 与问题反馈，隐藏 Discord 和项目官网推广入口；关于页面保留简介、版本与技术栈。上游桌面/Web 默认界面保留原有入口。源码、构建与自动化验证记录见 [native/README.md](native/README.md) 和 [NATIVE_TEST_REPORT.md](NATIVE_TEST_REPORT.md)。

---

## 反馈与上游

- 本仓库问题与建议：[Issues](https://github.com/MXJinjing/photocraft-hmos/issues)
- 上游 PhotoCraft（桌面 / Web）：[storytold/photocraft](https://github.com/storytold/photocraft)
- ArtCraft 社区 Discord：[discord.gg/artcraft](https://discord.gg/artcraft)

构建脚本与原生层细节见 [`native/README.md`](native/README.md)；装包与侧载见上文「从源码构建与安装 HAP」。

---

## 许可与声明

本项目与上游一致，采用 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 双许可，可任选其一（`MIT OR Apache-2.0`）。贡献默认采用相同许可。

上游版权与归属声明见 [NOTICE](upstream/photocraft/NOTICE) 和 [ATTRIBUTION.md](upstream/photocraft/ATTRIBUTION.md)。第三方代码及资源保留各自许可证；ArtCraft 品牌资源另受 [品牌许可](upstream/photocraft/docs/brand/LICENSE-brand.txt) 约束。

**本仓库是个人适配项目，与上游 PhotoCraft / ArtCraft 团队没有隶属或合作关系**，不代表其官方立场，亦不由其维护。

当前仍为早期开发版本，请勿依赖其完成重要交付；使用前请自行评估，编辑时请及时保存文件内容。

Adobe、Photoshop 等是 Adobe Inc. 的商标。PhotoCraft 是独立开源项目，与 Adobe 无关、未获其赞助或背书；文中名称仅用于说明兼容的工作流程。

---

## ⚠️ 移植必查：OHOS 平台判定与资源探测（2026-11-11 全项目强制）

OHOS triple 仍报告 `target_os = "linux"`。上游里靠 `#[cfg(target_os = "linux")]` 分派的 Linux 专属逻辑（cgroup / procfs / 内存探测 / 字体路径 / 系统目录）在鸿蒙应用沙箱里会被误用，而且编译链接全绿、只在运行时出怪错。PhotoCraft v0.22.0 曾因此把可用内存测成 `0`，所有稍大的照片都报 `not enough memory ... 0.0 GB is free`。

开工 / 每次上游升级后必做：① `grep -rn 'target_os = "linux"\|cfg(unix)' <上游>/crates` 逐个判断平台假设；② OHOS 分支只用 `#[cfg(target_env = "ohos")]`，Linux 分支加 `not(target_env = "ohos")`；③ 资源探测「测不到」返回 `UNKNOWN`，绝不返回 `Some(0)`；④ 用「文件小、解码内存大」的样本做真机前后对照验收。完整根因链、修复模板与验收手法见《craft-鸿蒙移植通用检查清单》文首 ⭐ 铁律与 §18。

> 出处（MLA）：「§18. PhotoCraft 追加经验」，*craft-鸿蒙移植通用检查清单.md*, 本地工作区 `C:/Users/mingh/WorkBuddy/2026-11-01-23-18-01/`, 11 Nov. 2026.

---

## ⚠️ 移植必查：关窗保存确认（2026-11-11 全项目强制）

凡能编辑文档、会产生未保存状态的项目，点系统窗口 X（或返回手势）**必须**先走引擎的「是否保存」确认；未保存时静默退出属**数据丢失级缺陷**。该链路跨 ArkTS 拦截层、Rust 逻辑相帧顺序、上游「允许关闭」信号三层，任一层缺失都能编译通过、正常启动，但点 X 就是不弹框。

开工 / 每次上游升级后必做：① 先 `grep` 本上游用什么表达「可以关窗」（`allow_close` / `close_requested` / `ui.status` / `CancelClose`），绝不照抄兄弟工程字段；② ArkTS 只订阅一个窗口级关窗事件并直连 `native.close(); return true;`；③ **头号根因**：Rust `tick` 必须放进 `ctx.run_ui` 的 pass 内、`ui()` 之前，否则 `ViewportEvent::Close` 当帧不可见 → 静默关窗；④ 绝不把「本帧没有 `CancelClose`」当成「无未保存」；⑤ 关窗期间强制出帧（`active || close`）；⑥ **真机三态人工验收** Save / Don't Save / Cancel，hilog 里 `RegisterListener` 只证明监听器注册，不等于修好。完整 12 项必查清单见《craft-鸿蒙移植通用检查清单》文首 ⭐ 关窗保存确认铁律、§15 / §15.1 与 §19。

> 出处（MLA）：「⭐ 关窗保存确认铁律」，*craft-鸿蒙移植通用检查清单.md*, 本地工作区 `C:/Users/mingh/WorkBuddy/2026-11-01-23-18-01/`, 10–11 Nov. 2026.
