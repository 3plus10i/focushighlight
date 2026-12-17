# FocusHighlight

在多窗口或多显示器环境中按 **Alt+Tab** 切换窗口时，FocusHighlight 会沿新窗口的边缘显示一圈短暂的光晕，帮助你找到当前窗口。默认高亮持续 600 毫秒，随后完全消失。光晕不抢占焦点，也不影响鼠标操作。

[下载 FocusHighlight.exe](https://github.com/3plus10i/focushighlight/releases/latest/download/FocusHighlight.exe) | [查看发布记录](https://github.com/3plus10i/focushighlight/releases)

适用于 Windows 10 和 Windows 11 x64。单文件运行，无需安装或管理员权限。

## 使用

1. 将 `FocusHighlight.exe` 保存到固定目录，双击运行。程序启动后驻留在系统托盘。
2. 双击托盘图标或再次运行程序打开设置。右键托盘图标可暂停、预览、设置开机自启或退出。
3. 调整颜色、边框、光晕、圆角和动画时间。点击顶部预览区可重播动画，点击底部“预览”可在设置窗口边缘查看实际效果。
4. 点击“保存”应用设置。恢复默认值时，在原按钮上再次确认，然后保存。

| 触发场景 | 高亮时机 |
| --- | --- |
| 仅 Alt+Tab（默认） | 使用 Alt+Tab 切换到其他窗口时 |
| 总是触发 | 前台窗口发生变化时，包括鼠标切换、打开新窗口和关闭窗口后焦点转移 |

![FocusHighlight 设置面板](docs/settings.png)

## 隐私与卸载

设置保存在 `%APPDATA%\FocusPulse\config.toml`。程序不保存按键内容，不收集遥测，也不自动更新。点击 GitHub 图标会在默认浏览器中打开本项目。

卸载时，先取消开机自启并从托盘退出，再删除程序和上述配置文件即可。

[开发与构建说明](dev.md) | [测试报告](docs/TESTS.md)
