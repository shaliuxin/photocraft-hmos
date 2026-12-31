# 上游补丁系列

`upstream/photocraft/` 里的树是 **纯净上游 v0.25.0 + 这里按序号应用的 4 个补丁**（2027-01-01 重生成到 0.25.0 基线；原 `0003-host-fonts` 已移除、编号保留空洞，见文末「补丁系列重生成到 v0.24.6 基线」节）。补丁只放「上游必须知道的那点事」，鸿蒙自己的代码在 `native/rust/`（适配层）和 `entry/`（ArkTS 侧），不进补丁。

| 文件 | 内容 | 规模 |
|---|---|---|
| `0001-host-frame.patch` | 宿主扩展点：`eframe` 可选、`host_input`/`host_logic`/`host_ui`/`host_exit`、`file_dialog::ParentFrame`、`self-update` 特性、直接依赖 `egui-wgpu`/`wgpu`；携带宿主**新文件** `app/host.rs`（非 eframe 的壳——ArkUI/XComponent——直接驱动 input/logic/ui 三段，`host_input` 对齐 `framework_before_input_with_repeat`）；把 `canvas/gpu_canvas/compositor_build.rs` 的 `eframe::wgpu::*` 改成直接 `wgpu::*`（无 eframe 的宿主构建才编得过）；4 个测试文件的 `logic_frame`/`ui_frame` 签名机械适配（`&mut frame` → `Some(&mut frame)`）；`app.rs` 的 eframe impl 继续委托 `host_input`，退出流程继续委托 `host_exit()`；**v0.22.0 起 `updates_ui.rs` 的整份自更新逻辑统一套上 `feature = "self-update"`**（上游新增 `requested`/`last_update`/`check_now` 后，裸 `not(wasm32)` 门控会让 `craft_update` 泄漏进 `default-features = false` 的宿主构建） | 557 增 / 80 删 / 22 文件 |
| `0002-engine-hooks.patch` | 引擎钩子：`installed_profiles::set_app_profile_dir`、`format::atomic::set_host_writer`、`text::cjk::set_ui_locale`、`i18n::set_host_locale`、`prefs/validate.rs` 的 OHOS 门控；另修 CJK 测试断言 `tests/it/system_locale.rs`（中文菜单标签）。旧版这里的 ArkUI 主题枚举、`crop_overlay_icons.rs` 断言修复与手写笔偏好说明随上游收敛/文件移除不再入补丁（见文末重生成节） | 145 增 / 10 删 / 6 文件 |
| `0004-chrome-sandbox-seams.patch` | 沙箱与外观：`Services` 的 `pick_open`/`pick_import`/`pick_save`/`pick_folder`/`sandbox_dir`/`documents_dir`/`path_pickers_only`/`always_pick_save`/`default_save`。旧版这里的 `ask_file` 同步直答、`window_fullscreen`、`host_titlebar`、`native_doc_windows`、`ThemeKind::chrome_css` 已迁往 `native/rust/` 适配层（`fullscreen.rs`/`chrome.rs`/`appearance.rs`/`file_open.rs` 等）或随上游收敛，不再入 vendor 树补丁 | 55 增 / 2 删 / 4 文件 |
| `0005-ohos-memory.patch` | **OHOS 可用内存探测（2026-11-11 真机修复）**：`raster/src/memory/system.rs` 在 `target_env = "ohos"` 下改走 `/proc/meminfo` 的 `MemAvailable`（保守上限 2 GiB、swap 记 0、`constraint_unreadable = false`），并把通用 Linux cgroup v1/v2 模块从 OHOS 构建中排除。OHOS 把 memory 控制器挂在 `/dev/memcg`、mountinfo 不带控制器名且应用沙箱不可读，通用探测器会 fail-closed 返回 `Some(0)`，使 `io::memory::available()` 为 0、导入预算 soft/hard 都为 0，任何普通照片都报「内存不足」；另加 2 条平台无关单测 | 157 增 / 7 删 / 1 文件 |

合计 914 增 / 99 删，**33 个文件**（4 个补丁）。v0.16 的分叉是 7,620 行 / 114 个文件。

**分区规则**：v0.24.6 重生成时把每个文件的完整差异只放进**一个**补丁（按它在旧系列里首次出现的补丁归属），四个补丁合起来正好是「纯净 v0.24.6 → 仓库树」的全量差异（30 个文件），互不重叠。所以补丁的 a 侧 blob 就是纯净 v0.24.6 本身，在纯净树上直接 `git apply` 即可干净应用，不需要靠旧版本 blob 做 3-way。上游把 `engine` crate 改名为 `engine-core` 后，`installed_profiles.rs`、`prefs/validate.rs` 仍随 `0002`（归属不变、路径更新）；`0001` 新增 4 个测试文件的签名适配也归 `0001`。原 `0003-host-fonts` 已移除（宿主字体加载迁至 `native/rust/src/lib.rs` 的 `install_host_fonts()`），**编号保留空洞**（0001/0002/0004/0005）以免破坏 `docs/native/upstream-sync.md` 对 0001/0005 的引用。

五个文件都是纯 `git diff --full-index` 输出（`a/upstream/photocraft/...` 前缀，在仓库根应用），不含提交信息；每个补丁为什么存在，看这张表。

**手写笔没有补丁**：0.18 的 `app.stylus.feed` 就是平台后端的投递入口，鸿蒙侧只做线格式与屏幕轴倾角，见 `docs/native/host-stylus.md`。

## v0.22.0 → v0.23.1 的冲突处理

上游在 2026-11-12 同时发布 v0.23.0 / v0.23.1，直接跳到最新正式版 v0.23.1。纯净树 3,138 → 3,311 个文件（新增 220 / 删除 47 / 修改 759），40 个补丁触及文件里 **21 个**被上游改动；`crates/ui-egui/src/i18n/*.tsv` 与 `crates/heif` 被移除，翻译目录外置成 `craft-i18n`。

仍用三方合并（`base` = 纯净 v0.22.0，`ours` = 纯净 v0.23.1，`theirs` = 已验证的 v0.22.0 宿主树）重放：**15 个**文件上游未动（直接带宿主版）、**20 个**自动合并、**4 个**宿主新增文件直接带过来，**只有 1 个文件 / 1 处**需人工取舍：

- `ui-egui/src/file_open.rs`：上游把 `drop_target()` 重构成调用新抽取的 `target_at()`，宿主补丁只把 `pub(crate)` 放宽为 `pub`（适配层要跨 crate 调用）。解法是**取上游新实现 + 保留 `pub` 可见性**——与 v0.21→v0.22 里 `updates_ui.rs` 的「上游逻辑 + 重套宿主变换」同一套路。

依赖层：egui 0.37.0 / egui-wgpu 0.37.0 / wgpu 30.0.1 / winit 0.30.13 全部不变，`wgpu-hal-30.0.1` 无需重 vendor；craft-libs rev 由 `1b34eba…` 变为 `6e03f65…`，新增 `craft-i18n` 与 `winprint` 依赖，由 `pins --write` + `cargo metadata` 带入。`upstream_sync.py versions --write` 把 `versionName` 设为 `0.23.1`、`versionCode` 设为 `230100`。

**坑（二进制归一化）**：合并脚本若对所有文件做 CRLF→LF 归一化，会改写 PNG/TTF/ICNS 等二进制资源，本次一度凭空多出 48 个「差异」文件。正确做法是**二进制按字节原样复制**，只对宿主改动过的文本文件做归一化与三方合并。

重生成后已在纯净 v0.23.1 上按序 `git apply` 5 个补丁，重放树 3,315 个文件与仓库树**逐字节一致**（真实内容差异 0，仅 0 个换行差异）。

## v0.21.0 → v0.22.0 的冲突处理

仍用三方合并（`base` = 纯净 v0.21.0，`ours` = 纯净 v0.22.0，`theirs` = 已验证的 v0.21.0 宿主树）重放宿主改动：33 个文件自动合并、4 个新文件直接带过来，**只有 2 个文件 / 2 处**需人工取舍：

- `ui-egui/src/app.rs`：上游 `on_exit` 里新增了 `captures.cancel_all` / `finish_captures`。保留宿主的单行 `self.host_exit();`——`app/host.rs` 里的 `host_exit()` 本来就把 save on exit、取消截图、收尾回答三件事都做了，不丢上游功能。
- `ui-egui/src/updates_ui.rs`：v0.22.0 把自更新扩充成带 `requested`/`last_update`/`check_now`/`dismiss_status` 的状态机。正确解法不是二选一，而是**取上游新逻辑 + 把宿主的 feature 门控变换统一重套到整个文件**：所有自更新块的 `not(wasm32)` 改成 `all(not(wasm32), feature = "self-update")`，wasm 兜底改成 `any(wasm32, not(feature = "self-update"))`。最终 0 个裸 `not(wasm32)` 残留。`Services.last_update` 是无门控的普通字段（类型不引用 `craft_update`），保持上游原样即可。

依赖层零漂移：egui 0.37.0 / wgpu 30.0.1 / winit 0.30.13 全部不变，`wgpu-hal-30.0.1` 无需重 vendor；新增的只是上游 `[patch.crates-io]` 里 4 行 `hayro-*`，由 `pins --write` 自动带入。

重生成后已在纯净 v0.22.0 上按序 `git apply` 4 个补丁，重放树 3,141 个文件与仓库树**逐字节一致**。（`0005` 为 2026-11-11 追加的第 5 个补丁，重放时按序号接在后面即可。）

## v0.20.1 → v0.21.0 的冲突处理

用三方合并（`base` = 纯净 v0.20.1，`ours` = 纯净 v0.21.0，`theirs` = 已验证的 v0.20.1 宿主树）重放宿主改动，29 个文件自动合并、4 个新文件直接带过来，只有 4 个文件 / 7 处需人工取舍：

- `engine/src/prefs.rs`（3 处）、`prefs/validate.rs`（2 处）：上游把宿主自加的手写笔偏好整块换成 `TabletInput`。宿主树里没有任何消费者，故采用上游版；ArkUI 主题与 OHOS 门控等宿主改动不受影响。
- `ui-egui/src/app.rs`：保留宿主把输入委托给 `host_input` 的单一实现，把上游新增的 `tablet_poll` 挪进 `host_input`；`ui()` 保留上游新增的缓存/spill 检查，参数仍用宿主的 `Some(frame)`。
- `ui-egui/src/app/frame.rs`：保留上游新增的 `home_screen_up()`、`memory_warning::tick`、`queue_web_places()`，签名仍用宿主的 `Option<&ParentFrame>`；`monitor_status::poll_frame` 与 `poll_file_dialog` 继续收 `parent`。

合并结果已用 `cargo check -p photocraft-ui-egui`（默认特性）与 `--no-default-features`（宿主路径）双双验过。

## 为什么是补丁而不是分叉

v0.16 的做法是把上游整份拷下来改，改了 114 个文件、7620 行。上游 v0.16→v0.18 有 58 个文件冲突、72 个冲突块，`ui-egui` 还被重排成目录结构，14 个改过的文件直接变成 `modify/delete`——单 `lib.rs` 重放 54 个补丁块有 47 个失败。

同样的升级，补丁系列只需重放一个 150 行的补丁。

## 应用与重放

当前树已经应用过，正常构建不需要再跑。换上游版本时见 `docs/native/upstream-sync.md` 的「replaying the patch series」：把新版本解到 `upstream/photocraft`，逐个应用补丁，冲突就地解决，再按上面的分区规则重新生成补丁（a 侧换成新版本）。

## 校验

重放结果必须与仓库内的树逐字节一致：

```sh
rm -rf /tmp/replay && mkdir -p /tmp/replay/upstream
git archive <tag> | tar -x -C /tmp/replay/upstream/photocraft
cd /tmp/replay && git init -q . && git add -A && git commit -qm base
for p in 0001-host-frame 0002-engine-hooks 0004-chrome-sandbox-seams 0005-ohos-memory; do
  git apply /path/to/repo/patches/$p.patch || break
done
diff -rq --exclude=.git --exclude=target upstream/photocraft /path/to/repo/upstream/photocraft
```

`diff` 应无输出。若仓库工作树是 Windows 检出的 CRLF，差异只允许出现在换行符上；把补丁与基线统一成 LF 后应完全为空。

## v0.24.5 vendor 树状态说明（2026-12-10）

`upstream/photocraft/` 树经三方合并（base＝纯净旧版、theirs＝宿主树、ours＝纯净新版）已升级到 **v0.24.5**（上游 tag `v0.24.5`，sha `3100335c`，2026-12-10 发布；改动 371 改 / 102 增 / 删 1，`crates/tablet` 整目录移除、tablet 输入并入 craft-libs）。上表五个补丁的 **a 侧基线仍是 v0.23.1**，因此「纯净 v0.23.1 + 补丁系列」不再等于当前 vendor 树；把补丁系列重生成到 0.24.5 基线（a 侧 blob 替换、分区规则重划）列为后续治理任务。治理完成前同步宿主树一律走三方合并，不要靠补丁重放取树。

本轮（0.24.4→0.24.5）三方合并的人工取舍仅 2 处：`crates/ui-egui/Cargo.toml` 保留宿主 self-update 门控注释并采纳上游新增 `platform-trash` feature；`crates/ui-egui/src/lib.rs` 保留宿主 `SaveWindowFn` 条件导出（`#[cfg(feature = "eframe-host")]`）并采纳上游新增 `TrashFn`。另：上游把 `framework_before_input` 降级为 `#[cfg(test)]` 包装（正式入口改为 `framework_before_input_with_repeat(ctx, shortcuts_repeat)`），宿主 C 类新增文件 `app/host.rs` 的 `host_input` 已同步改为桌面 `raw_input_hook` 同款调用（先算 `brush_shortcut_repeats` 再传参）。

## v0.24.6 vendor 树状态说明（2026-12-11）

`upstream/photocraft/` 树经三方合并（base＝纯净 v0.24.5、theirs＝宿主树、ours＝纯净 v0.24.6）已升级到 **v0.24.6**（上游 tag `v0.24.6`，sha `3d66f4ef`，2026-12-10 22:33 UTC 发布；改动 90 改 / 5 增 / 删 2：`crates/automation/tests/it/scratch_save.rs` 与 `crates/compose/tests/it/scratch_retry.rs` 移入各自 `tests/global_state/`（新增 main.rs），属测试重构）。craft-libs rev `16bddc30` → `56454726`（native/rust/Cargo.toml 12 处 pins）；egui `c4550042` / winit `3fd7ae64` 不变。i18n 判定 **REUSE**：`craft-i18n.rev` 文件要求 `e56d2624`，与本机 checkout 一致，语言包无需改动。

本轮三方合并**零冲突**（B 类重叠仅 4 个：`crates/engine-core/src/prefs/validate.rs`、`crates/text/src/cjk.rs`、`crates/ui-egui/src/app/frame.rs`、`crates/ui-egui/src/lib.rs`，git merge-file 全部自动合并）。强校验：stage_tree 相对纯净 0.24.6 恰差 29 个宿主改文件 + `app/host.rs`，纯净侧零独有。上表五个补丁的 **a 侧基线重生成到 0.24.6 已于同日完成**，见文末「补丁系列重生成到 v0.24.6 基线」节；此后同步宿主树可直接靠补丁重放取树。

## 补丁系列重生成到 v0.24.6 基线（2026-12-11）

生成器为 `work/upgrade_0246/regen_patches_0246.py`，基线是纯净上游 v0.24.6（tag sha `3d66f4ef`）。流程：快照纯净树与宿主树（字节级、过滤 EXCLUDE_TOP）→ 硬断言差异集等于 OWNER 映射 → 临时 git repo（纯净树为 HEAD）→ 覆写宿主字节 → `git diff --cached --full-index --binary` → 按 `diff --git` 分段路由到补丁。产出从 5 个补丁收敛为 **4 个**：

- **0003-host-fonts 移除**：`text/cjk_fonts.rs` 已与纯净上游一致；宿主字体加载迁至适配层 `native/rust/src/lib.rs` 的 `install_host_fonts()`（用上游 0.24.1 引入的 `craft::ui::fonts::OnDemandFonts`），不再需要 vendor 树补丁。编号保留空洞（0001/0002/0004/0005），不重排，以免破坏 `docs/native/upstream-sync.md` 对 0001/0005 的引用。
- 旧系列 40 个触及文件中 **14 个退出补丁**：8 个与纯净上游已一致（`Cargo.lock`、`ime_tests.rs`、`cjk_fonts.rs`、`file_open.rs`、`invoke.rs`、`dispatch.rs`、`title_bar.rs`、`theme.rs`）；6 个被上游删除（`engine/src/prefs.rs`、`tests/it/crop_overlay_icons.rs`、`panels/titlebar/tests.rs`、`path_pick.rs`、`path_pick_tests.rs`、`window_fullscreen.rs`）。
- **4 个新测试文件**（`logic_frame`/`ui_frame` 签名适配）归入 `0001`；上游 `engine` → `engine-core` crate 改名使 `installed_profiles.rs`、`prefs/validate.rs` 路径更新但仍归 `0002`。
- `app/host.rs` 工作树曾为 CRLF（autocrlf 检出 artifact 沿拷贝链传播），已 `sed 's/\r$//'` 归一为 LF（3,844 → 3,774 字节，恰减 70 个 CR），与 git 索引逐字节一致；补丁与基线统一 LF。注意此环境下 `grep -c`/`awk` 对含 CR 文件检测不可靠，**以 `od -c` 为判据**。

校验结果：纯净 v0.24.6 树上按序 `git apply` 4 个补丁 **0 拒绝**，重放树与仓库树 `diff -rq` **无输出**（逐字节一致）。旧 5 补丁（v0.23.1 基线）备份在 `work/upgrade_0246/patches_backup_v0231/`。

## v0.25.0 vendor 树状态说明（2027-01-01）

`upstream/photocraft/` 树已替换为 **纯净 v0.25.0**（上游 tag `v0.25.0`，sha `ce1b4ec`，`git ls-remote` 实证）。纯净树用 `work/upgrade_0250/verify_tag_tree.py` 对照 GitHub trees API 清单（`_v0250/tree_v0250.json`）逐 blob 校验 git blob sha1：**7607 个 blob，0 缺失 / 0 不符 / 0 多余**，与 tag 逐字节一致。

补丁系列用 `work/upgrade_0250/regen_patches_0250.py` 重生成到 0.25.0 基线：**4 个补丁 / 33 个文件**（0001=22 +557/-80、0002=6 +145/-10、0004=4 +55/-2、0005=1 +157/-7，合计 +914/-99）。生成器带 OWNER 硬断言（快照差异集必须等于映射表，未登记差异直接 FATAL），纯净树上按序 `git apply` **0 拒绝**，重放树与仓库树 `diff -rq` **逐字节一致**。

相对 0.24.6 系列（30 文件）的新增登记（均归 `0001`）：触控导航与手写笔宿主扩展 `touch_nav.rs` / `input/stylus.rs` / `canvas/paint_tool.rs`（#120）；3 个上游测试文件的 `logic_frame`/`ui_frame` 签名机械适配（`palette_screen_mode_tests.rs` / `batch_set_action_tests.rs` / `batch_step_memory_tests.rs`，`&mut frame` → `Some(&mut frame)`）；`Cargo.lock` 的 `egui-wgpu`/`wgpu` 依赖条目。

依赖与版本：craft-libs pin `a7a019e1`（与上游一致）；craft-i18n rev `3cce58e1cf01` 与 `craft-i18n.rev` 匹配，i18n 判定 **REUSE**；`versionName` 0.25.0 / `versionCode` 250000（`upstream_sync.py check/pins/versions` 全过）。

真机全量测试 2027-01-01（设备 46G0225429001073，HALF_FOLD 态）：启动与中文 UI、11 个顶级菜单遍历、新建文档对话框、文档创建（1920×1080 RGB/8）、工具与图层面板响应、关窗「未保存的更改」确认弹窗均通过；hilog `PhotoCraft IME attached/detached` 生命周期日志完整。IME 提交与退格删除在 HALF_FOLD 态无法注入取证（软键盘窗口 [0,1689,2472,1607] 落在物理下半屏、快照捕获区外，注入点击 0 条 deleteLeft），与 2026-12-12 结论一致。
