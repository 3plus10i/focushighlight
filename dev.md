# FocusHighlight 开发说明

## 构建

使用 Rust stable 的 `x86_64-pc-windows-msvc` 工具链、Visual Studio C++ Build Tools 和包含 `rc.exe` 的 Windows SDK。开发环境为 Rust/Cargo 1.95.0、MSVC 14.51.36231、Windows SDK 10.0.26100.0。

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
cargo build --release --locked
```

公开发布使用 `pwsh -NoProfile -File release.ps1` 编译并检查本地路径。发布文件为 `target\release\FocusHighlight.exe`。仓库通过 `.cargo/config.toml` 启用静态 CRT，Release 使用 s 优化、完整 LTO、单代码生成单元、abort 和符号剥离。构建脚本生成原生图标和版本资源，对设置界面使用的 OpenGL 等系统库启用延迟导入。

## 运行结构

- `src/win/mod.rs` 在一个线程中阻塞等待窗口消息、目录变更、设置进程退出与单次动画计时器。空闲时没有业务轮询。
- `src/win/focus.rs` 监听 `EVENT_SYSTEM_FOREGROUND` 和 `EVENT_SYSTEM_SWITCHEND`。按 DWM 可见边界定位，忽略桌面、任务栏、切换器及辅助窗口。最大化或整屏窗口向内绘制，使用直角。
- `src/trigger.rs` 在“仅 Alt+Tab”模式下，允许同一目标窗口的前台事件与切换完成事件相隔最多 500 ms，以任一顺序配对。为兼容缺失完成通知的情况，`src/win/shortcut.rs` 使用 Windows Raw Input 辅助识别 Alt+Tab。只保留 Alt、Tab、Esc 相关状态及时间，其他按键立即丢弃，不拦截、不转成文本、不写入文件。在组合键释放前后 200 ms 内关联实际前台变化，Esc 取消待处理组合键。暂停或使用“总是触发”时注销该输入监听。
- `src/raster.rs` 和 `src/win/overlay.rs` 将边框拆成四条互不重叠的分层窗口，缓存上次的预乘 BGRA 位图和内存 DC。动画仅更新合成透明度。
- `src/animation.rs` 按实际经过时间采样。渐入采用二次缓出，渐出采用 Smoothstep。目标间隔为 1000/60 ms，渐入首次采样在 5 ms，保持阶段跳过重复绘制。
- `src/panel.rs` 用 egui 和 glow 绘制设置面板，使用系统中文字体。`--settings` 启动独立进程，关闭后释放界面资源。托盘进程通过 `WM_COPYDATA` 接收预览草稿，保存后通过目录变更通知重读配置。
- `src/win/tray.rs` 和 `src/win/startup.rs` 管理托盘和当前用户启动项。仅在用户操作时更改 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下的 `FocusHighlight` 值。移动 EXE 前应先关闭自启，移动后再开启。

## 配置

首次运行创建 `%APPDATA%\FocusPulse`，保存时原子替换该目录的 `config.toml`。文件使用 UTF-8。外部编辑触发 55 ms 合并等待，下次切换应用新参数。已打开的设置面板保留当前草稿。

```toml
trigger = "AltTab"    # AltTab / Always
color = "#009DFF"     # 六位十六进制 RGB
width = 5             # 1–20 px
glow = true
radius = 10           # 0–40 px
opacity = 90          # 10–100 %
corner = 0            # 0–64 px
fade_in = 30          # 0–500 ms
hold = 70             # 0–1000 ms
fade_out = 500        # 50–2000 ms
theme = "System"      # System / Light / Dark
```

像素参数使用物理像素。缺项使用默认值，超范围整数限制到允许范围。旧配置的 `curve` 字段会忽略，已有的数值圆角继续生效。语法或类型有误时，启动采用默认值，运行期间保留上一份有效配置。

## 验证与资源

[测试报告](docs/TESTS.md) 列出实测结果和复测步骤。使用 `cargo build --release --locked --features eframe/__screenshot` 可临时启用面板截图，通过 `EFRAME_SCREENSHOT_TO` 指定 PNG 路径并以 `--settings` 启动。发布前使用 `release.ps1` 重新编译。

应用图标由 `build.rs` 生成。设置中的项目链接使用 [GitHub 官方标志](https://brand.github.com/foundations/logo)，`src/github.alpha` 存储 64 × 64 的透明度数据。
