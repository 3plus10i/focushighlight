# FocusHighlight 1.0 测试报告

2026-12-17，Windows 10 x64 19045。所有内存数值均为进程工作集快照，1 MiB 等于 1,048,576 字节。

## 本地修复版

Windows 10 双屏实测中，系统切换器经过 ForegroundStaging 和 MultitaskingViewFrame 后激活目标窗口，没有收到 SWITCHEND。修复后点击已有窗口保持底色 #F4F6FA，快速 Alt+Tab 和长按 350 ms 后目标边缘分别读到 #18A6FF 和 #19A6FE。切换到总是触发后普通窗口切换也显示高亮。

本地修复版 SHA-256 为 `2D81C3645E29FF816DDECEA580302AE667EF41EFE598BAFEEC932E6FCBF72CBC`。

## 原始 v1.0.0 发布文件

`FocusHighlight.exe` 大小为 2,124,288 字节，SHA-256 为 `CB2983E4E143181F3125B4DECE9B4391817A4C8AFD630063D4D0AA838FBA9890`。

| 项目 | 发布构建实测 |
| --- | --- |
| 代码检查 | 格式检查、Release Clippy 警告视为错误均通过 |
| 自动测试 | 11/11 项通过，覆盖事件顺序、时间戳回绕、快捷键取消与过期、普通前台切换、配置兼容、曲线、边缘绘制和面板交互 |
| 设置操作 | 使用 egui 模拟点击，验证触发模式切换、原地确认、点击别处取消、确认超时、恢复默认和 GitHub 链接目标 |
| 外观 | 由同一面板代码的截图构建生成[浅色](settings.png)与[深色](settings-dark.png)画面 |
| 后台启动 | 隔离配置启动时 7,516,160 字节，约 7.17 MiB，未加载 OpenGL |
| 空闲 | 4 秒内进程累计 CPU 时间均为 15.625 ms，计数器无可见增长 |
| 再次运行 | 第二实例转发请求后退出，设置进程工作集 121,700,352 字节 |
| 关闭设置 | 设置进程退出，后台工作集 7,639,040 字节，约 7.29 MiB，未加载 OpenGL |

发布测试时桌面处于锁屏状态。两种模式的事件判断通过了模拟测试，真实 Alt+Tab 快切、长按和鼠标切换的端到端效果尚未复测。Windows 11、混合 DPI、负坐标屏幕、长时间运行、开机自启写入及登录恢复也待验证。

## 开发期基线

以下测量来自加入触发模式前的开发构建。测试机连接两台 1920 × 1080、96 DPI 显示器。[原始测试记录](desktop.log) 包括 32 个延迟样本、进程资源和当时的设置。发布文件的体积和工作集见上表。

- 两个不同尺寸的 WinForms 窗口交替激活，500/500 次系统切换调用成功。GDI 对象保持 15 个，USER 对象保持 9 个，句柄保持 146 个。该项不能替代长时间运行测试。
- 32 次程序化切换中，26 次在 50 ms 内检测到高亮。中位数 41.99 ms，按升序第 31 个样本计算的 P95 为 52.06 ms，最大 65.45 ms。测试从调用 `SetForegroundWindow` 前计时，至读回边缘蓝色像素为止，包含桌面合成和采样开销。
- 普通窗口与最大化窗口四边均可见，边缘命中原窗口。暂停后自动高亮停止，手动预览仍有效。外部更新配置后颜色改变，写入损坏的 TOML 后保留上一份有效颜色。
- 默认最大化可见区域 1920 × 1040 时，按边条面积估算 DIB 像素缓冲约 358 KiB。未测量 GPU 利用率和实际显示帧率。

| 高亮 | 渐隐 | 结束 |
| --- | --- | --- |
| ![高亮](pulse.png) | ![渐隐](fade.png) | ![结束](clear.png) |

下表来自更早的后端选型测试。固定静态 CRT、LTO、单代码生成单元、abort 和符号剥离，每组读取一次设置进程快照。

| 后端 | opt-level | EXE 字节 | 设置进程工作集 |
| --- | --- | ---: | ---: |
| glow | s | 2,116,608 | 118.76 MiB |
| glow | z | 1,928,192 | 118.93 MiB |
| wgpu | s | 4,300,288 | 285.08 MiB |

## 复测

按 [dev.md](../dev.md) 完成构建，退出日常实例，在可交互的 Windows 桌面上使用 PowerShell 7。脚本会创建并切换测试窗口，发送短按和长按 Alt+Tab，再切换至“总是触发”测试延迟。请保持桌面可用。测试配置及截图保存在 `target\test-*`。

```powershell
pwsh -NoProfile -File tests/desktop.ps1 -Cycles 500 -Panel
pwsh -NoProfile -File tests/desktop.ps1 -Tray
```

可选对照编译使用当前源码，在 `target\compare-*` 中独立构建。首次构建 wgpu 需要额外下载依赖。

```powershell
pwsh -NoProfile -File tests/compare.ps1 -Variant wgpu
pwsh -NoProfile -File tests/compare.ps1 -Variant z
```
