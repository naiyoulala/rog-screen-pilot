# ROG Screen Pilot

Windows x64 托盘工具，用 Rust 和 GPUI 开发。首版通过 Windows 的 DDC/CI 接口直接调节 ROG XG27UCS 的亮度和对比度。

## 安装与使用

运行 `dist/ROG-Screen-Pilot-0.1.0-Setup-x64.exe`。安装程序会在当前用户的程序目录中安装应用，在开始菜单创建快捷方式。未设置开机自启。

- 单击托盘红色图标打开或收起面板。图标可能位于托盘的隐藏图标区。
- 点击滑轨或拖动滑块即可调整数值。每次打开面板都会重新读取显示器，启动时不会写入默认值。
- 点击面板外部即可收起。再次从开始菜单启动会唤回同一个进程。
- 右键单击图标，选择“退出 ROG Screen Pilot”。退出后可从 Windows 的“已安装的应用”中卸载。

## 设备与限制

程序按硬件 ID `AUS2754` 或完整型号 `XG27UCS` 匹配。它不会自动改用笔记本内屏或其他型号。若有两台匹配的显示器，或复制模式下无法确定目标，程序将禁用调节。

若面板显示未连接或部分不可用，请检查视频连接、显示器菜单中的 DDC/CI 开关，以及当前 HDR 或画面模式是否限制相应设置。重新连接后收起并再次打开面板。若读回值与请求不一致，面板会提示设置未生效，并显示实际值。

本版面向 Windows 10/11 x64。需要支持 Direct3D 11 的显卡驱动和 Microsoft Visual C++ x64 运行库。安装包未签名。

## 开发与打包

准备 Rust stable（x86_64-pc-windows-msvc）、Visual Studio C++ 桌面生成工具、带有 fxc.exe 的 Windows SDK 和 NSIS 3。用 PowerShell 在仓库根目录运行下列命令。

```powershell
.\installer\build.ps1
```

也可以指定 NSIS 编译器路径。

```powershell
.\installer\build.ps1 -MakeNSIS "C:\Program Files (x86)\NSIS\makensis.exe"
```

脚本运行测试、构建 Release 版本并输出安装程序到 `dist`。仅运行应用可用 `cargo run --release --locked -- --show`。省略 `--show` 时首个实例仅显示托盘图标。

| 文件 | 职责 |
| --- | --- |
| `src/main.rs` | 托盘、单实例唤起和事件分发 |
| `src/panel.rs` | GPUI 界面、滑块拖动和状态反馈 |
| `src/shell.rs` | Windows 浮窗定位、缩放与显示 |
| `src/monitor.rs` | 目标识别、物理显示器句柄管理、亮度与对比度读写 |
| `src/control.rs` | 后台串行写入、合并连续请求、最终回读 |
| `installer/setup.nsi` | 当前用户安装、升级保护和卸载 |

`cargo test --locked --release` 使用模拟数据，不改动显示器。实机检查时先记录两个原值，逐项微调并核对另一项保持不变，最后恢复并确认读数。
