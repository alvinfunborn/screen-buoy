# Screen Buoy

[官网](https://alvinfunborn.github.io/screen-buoy/) · [作者与更多项目](https://alvinfunborn.github.io/?utm_source=screen-buoy&utm_medium=readme&utm_campaign=related) · [下载最新版](https://github.com/alvinfunborn/screen-buoy/releases/latest) · [通过 Ko-fi 支持开发](https://ko-fi.com/alvinfunborn?utm_source=github&utm_medium=readme&utm_campaign=screen-buoy)

> 跨平台（Windows / macOS）、全局可交互的屏幕Hint导航与自动化工具
> 灵感源自Fluent Search与mousemaster，支持多屏与复杂交互

---

App 和[官网](https://alvinfunborn.github.io/screen-buoy/)现支持 17 种语言。App 默认跟随系统，可在设置页顶部手动选择并自动保存；阿拉伯语采用从右到左布局。详见[国际化说明](docs/internationalization.md)。

## 需求背景

典型场景：
- 多屏下快速切换焦点
- 在任意区域生成Hint并自定义操作
- 支持长按、组合键、方向键等高级交互

---

## 核心特性

- 🖥️ 跨多显示器全局Hint导航
- 🟦 支持空白区域Hint，非仅可点击元素
- ⌨️ 丰富的键盘交互（长按、组合、方向键、滚轮、拖拽等）
- 🛠️ 完全可配置的Hint样式、类型、行为
- 🪟 支持窗口遮挡检测，Hint顺序更智能
- 🏁 一键启动、托盘管理、开机自启
- 🧩 Tauri+React+Rust高性能实现

---

## 使用示例

- **多屏Hint导航**
  ![image](./docs/hints.png)

- **移动Hint**
  ![image](./docs/move.gif)

- **复杂交互**
  - 右键
  ![image](./docs/right_click.gif)
  - 双击
  ![image](./docs/double_click.gif)
  - 滚动
  ![image](./docs/scroll.gif)
  - 拖拽
    ![image](./docs/drag.gif)

- **忽略Hint直接在光标位置开始复杂交互**
  ![image](./docs/space.gif)

---

## 同一作者的工具

- **[BeaconHop](https://alvinfunborn.github.io/beaconhop/?utm_source=screen-buoy&utm_medium=readme&utm_campaign=related&handoff=1#screen-buoy)** — 先用 BeaconHop 切到目标窗口，再用 Screen Buoy 点里面的控件。链接里有分步演示。
- **[DynCursor](https://alvinfunborn.github.io/DynCursor/?utm_source=screen-buoy&utm_medium=readme&utm_campaign=related)** — 看一眼鼠标指针，就知道当前的输入语言。

## 实现原理

Screen Buoy 通过平台原生的辅助功能 API 跨进程、跨窗口地枚举所有 UI 控件（如按钮、文本框、窗口、菜单等）。

#### Windows

使用 **Windows UI Automation** —— 微软官方自动化 API：

- 利用 Rust 的 `windows` crate 调用 UI Automation COM 接口，枚举所有桌面窗口和控件
- 获取每个控件的类型（ControlType）、名称、可见性、可交互性、屏幕坐标、窗口层级等属性
- 通过全局键盘钩子（`SetWindowsHookEx`）捕获和过滤按键

#### macOS

使用 **macOS Accessibility API** 和 **Core Graphics**：

- 通过 Accessibility API（`AXUIElement`）枚举各应用的窗口和 UI 控件
- 直接使用 AX role（如 `AXButton`、`AXTextField`）匹配提示样式，兼容旧版数字类型配置
- 使用 Core Graphics 事件监听（`CGEventTapCreate`）进行全局键盘监控
- 需授予 **辅助功能** 权限；如果键盘监听不可用，同时允许 **输入监视**（系统设置 > 隐私与安全性）

#### 共同

- 结合自定义控件类型映射和过滤规则，生成 Hint 候选点
- 支持多屏幕、多窗口、遮挡检测等复杂场景
- 后端将控件信息和 Hint 数据传递给前端/Overlay 进行渲染和交互

---

## 安装与使用

##### 方式一：直接下载

**Windows：**

1. 前往 [Releases 页面](https://github.com/alvinfunborn/screen-buoy/releases) 下载最新的 `ScreenBuoy.exe` 和 `config.toml` 文件。
2. 将 `ScreenBuoy.exe` 和 `config.toml` 放在同一目录下。
3. 双击运行 `ScreenBuoy.exe`，系统托盘会出现 ScreenBuoy 图标。
4. 如需自定义配置，可直接编辑同目录下的 `config.toml` 文件，保存后重启程序生效。

**macOS：**

1. 从 [Releases 页面](https://github.com/alvinfunborn/screen-buoy/releases) 下载 `screen-buoy-macos.zip`，解压后将 `ScreenBuoy.app` 放进「应用程序」。
2. **1.2.1 起**：发布构建包含 Apple Silicon 和 Intel 两种架构；首次运行自动创建 `~/Library/Application Support/com.screen-buoy.dev/config_macos.toml`，并保留已有配置。旧版 1.2.0 为 arm64，仍需旁置 `config_macos.toml`。
3. 当前社区构建采用 ad-hoc 签名，尚未完成 Developer ID 签名和公证。确认下载来源后，若 Gatekeeper 阻止打开，可仅移除此 App 的隔离标记：
   ```bash
   xattr -dr com.apple.quarantine /Applications/ScreenBuoy.app
   ```
4. 权限不足时，设置界面会显示当前状态和系统设置入口。允许「辅助功能」；键盘监听仍未连接时，同时允许「输入监视」。请授权界面列出的那份 App，替换 App 后可能需要重新添加权限项并重启。
5. 菜单栏图标的菜单可打开设置。按 **Option+H** 显示 Hint；鼠标箭头始终可见。

发布版本请从 [Releases](https://github.com/alvinfunborn/screen-buoy/releases) 下载。构建、签名和验收说明见 [macOS 发布指南](docs/macos-release.md) 与 [验证矩阵](docs/macos-validation.md)。

- **托盘 / 菜单栏图标**：从菜单打开设置（Windows 也支持双击）
- **开机自启**：可在设置中开启
- **配置文件**：详见 `config.toml`

##### 方式二：源码编译运行

```bash
# 克隆仓库
git clone https://github.com/alvinfunborn/screen-buoy.git
cd screen-buoy

# 安装依赖
npm install

# 构建Tauri后端
cd src-tauri
cargo build

# 开发模式启动
cd ..
npm run tauri dev

# 构建发布版本
npm run tauri build
```

- **托盘图标**：双击可打开设置界面
- **开机自启**：可在设置中开启
- **配置文件**：详见`src-tauri/config.toml`

---

## 默认键位

- 运行时
  - Alt+H: 显示Hints
- Hints显示时
  - Esc: 退出Hints
  - 短按HintKey: 在Hint位置左键点击并退出
  - 长按HintKey：在Hint位置进入Hold模式
  - 短按Space：在鼠标光标位置左键点击并退出
  - 长按Space：直接在光标位置进入Hold模式
  - 方向键: 平移Hints和光标
- Hold模式:
  - Esc: 退出Hint
  - LShift: 左键点击
  - HintLeftKey: 悬停到Hint并退出，不点击
  - Enter: 双击
  - RShift: 右键点击
  - HintRightKey: 右键点击并退出
  - 方向键: 拖拽
  - ESDF/IJKL: 滚动

---

## 高级设置

##### 1. HintKey, HintRightKey, HintLeftKey

- **HintKey**：主Hint触发键(Hint的最后一位字符)，通常用于激活Hint、移动到Hint位置、执行主操作（如左键点击）。
- **HintRightKey**：在长按HintKey的基础上，按下此键可触发右键点击等扩展操作。
- **HintLeftKey**：按住HintKey，再按其左侧键，将鼠标悬停到Hint并退出，不点击。例如提示码是 `FK`，按住 `K` 再按 `J` 即可，无需等待长按时间。

这些按键可在`keybinding`配置中自定义，适配不同用户习惯。

“悬停并退出”可在“Hint内快捷键”中配置。旧配置若仍仅将 `HintLeftKey` 绑定到“点击并退出”，加载时会采用新的悬停默认值；自定义绑定和显式设置的悬停绑定会保留。

##### 2. keyboard配置的按键注册

- **propagation_modifier**：指定哪些修饰键在 Hint 激活时会被传递。
- **available_key**：定义所有可用的按键及其键码，便于自定义绑定。
- **map_left_right**：为部分按键定义"左/右"映射关系，支持更灵活的组合操作。

> **说明：** Windows 和 macOS 使用独立配置文件（`config.toml` 和 `config_macos.toml`）。macOS 使用原生键名：`LCmd`/`RCmd`（Command）、`LOption`/`ROption`（Option）、`LControl`/`RControl`（Control）。

macOS 键码使用原生十进制数值：Return/Enter = 36、Tab = 48、Space = 49；左/右/下/上方向键 = 123/124/125/126。HintKey 及其左右侧键是动态指代，没有固定键码。

示例（Windows `config.toml`）：
```toml
[keyboard]
propagation_modifier = ["LCtrl", "RCtrl", "LAlt", "RAlt", "LWin"]

[keyboard.available_key]
Back = 8
Tab = 9
LWin = 91
...

[keyboard.map_left_right.K]
right = "L"
```

##### 3. keybinding配置的按键绑定

**keybinding**用于定义Screen Buoy各类操作的快捷键绑定。你可以根据自己的习惯，灵活配置不同场景下的按键行为。

设置 → 快捷键 → 显示 Hint 中，单独按键与组合快捷键可以分别开启或关闭；修改自动保存，重启应用后生效。macOS 的单独按键可选择 Caps Lock，或左/右 Option、Command、Control、Shift，默认选择左 Option，首次需手动开启。单独按下并在 300 毫秒内松开时显示 Hint；长按、其他按键、鼠标点击、拖动或滚动会取消触发。游戏中建议关闭单独按键。两种方式都关闭时，仍可打开应用设置重新开启。

选择并启用 Caps Lock 后，轻点显示 Hint，再按一次退出。运行期间 ScreenBuoy 将 Caps Lock 临时映射为 F20 并拦截该键，因此会占用 F20，Caps Lock 也无法切换大小写或输入法。退出应用后恢复。若大写锁定已开启，或系统已有冲突的键盘映射，设置页会提示暂时无法使用。使用 Karabiner 等改键工具时，实际触发取决于改键后的输出。

显示 Hint 或按住目标时，按当前未使用的键也会取消，例如未绑定的 F1、F2、Page Up 或 Page Down。取消键不会传给前台应用。有效 Hint 字符、当前操作键和修饰键保留原有行为。

对应配置项为 `single_key_enabled`、`single_key`、`hotkey_enabled` 和原有的 `hotkey_buoy`。旧配置默认保持组合快捷键开启、单独按键关闭；关闭某种方式会保留其按键配置。Windows 当前仅提供组合快捷键开关。

###### Hold At Hint说明

**Hold At Hint**是Screen Buoy的核心交互方式之一。当你输入Hint后，长按HintKey（Hint的最后一个字符），会进入Hold模式，此时可以在Hint位置执行更多操作（如拖拽、滚动、右键点击等）。
你也可以在Hint激活时直接长按Space等自定义按键，直接在当前鼠标光标位置进入Hold模式。
这些进入Hold模式的方式都可以通过`hold_at_hint`配置灵活定制。

Hold 模式下，“移动光标”微调鼠标位置（提示随之移动），“拖拽”按住鼠标左键移动，“滚动”滚动光标位置的内容。此状态下方向键默认用于拖拽，移动光标默认不绑定按键；选中 Hint 前，方向键用于移动提示和光标。

###### 配置结构

- **global**：Hint未选中时的全局快捷键（如左键点击、退出Hint、直接进入Hold模式等）
- **at_hint**：处于Hold模式时的操作快捷键（如左键点击、右键点击、双击、拖拽、滚轮等）

**示例：**
```toml
[keybinding.global]
move_to_hint = ["HintKey"]
exit = ["Esc"]
hold_at_hint = ["HintKey", "Space"]

[keybinding.at_hint]
left_click = ["LShift"]
right_click_exit = ["RShift", "HintRightKey"]
double_click = ["Enter"]
```
你可以根据自己的需求，增删或修改这些绑定，实现个性化的Hint交互体验。

##### 4. hint grid配置

- **rows/columns**：指定网格的行数和列数。
- **show_at_rows/show_at_columns**：指定在哪些行/列显示Hint，支持灵活定制。
- **hint_type**：指定该网格Hint的类型，可关联不同的样式和行为。

示例：
```toml
[hint.grid]
rows = 4
columns = 5
show_at_rows = [1, 2, 3, 4]
show_at_columns = [1, 2, 3, 4, 5]
hint_type = "default"
```

##### 5. hint style配置

- **style**：自定义CSS样式，支持背景色、字体、边框等。
- **z_index**：控制不同类型Hint的层级，避免遮挡。
- **element_control_types**（Windows）：UI Automation 控件类型编号。
- **element_ax_roles**（macOS）：原生辅助功能角色，可在设置中直接选择。例如 `tab` 对应 `AXTabGroup` / `AXTabButton` / `AXTab`，`text` 对应文本输入控件和 `AXStaticText`。角色列表为空的样式仍可用于网格提示。

旧版 Mac 默认分组在加载时升级为原生角色分组；自定义数字类型配置保留原有角色对应关系、颜色和层级。保存后持久化角色列表；清空角色列表会停止该组的控件匹配。

示例（Windows）：
```toml
[hint.types.button]
style = """
{
  background-color: rgba(122, 164, 243, 1);
  color: #111111;
  font-size: 11px;
}
"""
z_index = 4
element_control_types = [50021, 50026, ...]
```

---

## Hint 字符顺序

`hint.charsets` 的每一行对应编码的一位。每行把熟悉、好按的字符放前面：
先使用靠前字符的组合，再逐步加入后面的字符；同一档内尽量交错首字母。
例如两行分别为 `A S D` 和 `J K L`，分配顺序是
`AJ | SJ AK SK | DJ AL DK SL DL`。

主字符集的所有组合用完后，才加入 `charset_extra` 中的前缀
（通常是先用完两位 hint，再使用三位 hint）。较长编码的前缀和后续字符
按同样规则一起逐步扩展，因此额外前缀也应按好按程度排序。
同一次显示期间，追加新 hint 不会改变已有编码。交错分配能减少连续相同前缀，
但不保证位置相邻的标签一定不会重叠。

默认每位保留 28 个字符：首位优先 `F J D K`，末位优先 `D K S L`，
方便按住末位后操作相邻键；数字放在最后。为便于辨认，继续排除
`I、0、1、5、8`。额外前缀为 `A Q Z ; -`，不能与首位字符集重叠。
容量保持为 784 个两位 hint，共 4,704 个 hint。

## 性能

Screen Buoy 追求低资源占用的同时保证 Hint 生成的实时性。
- **内存占用**：常驻后台时约 50~120MB，取决于显示器数量和屏幕上的 UI 元素数量。
- **CPU 占用**：空闲时通常低于 1%。UI 元素扫描默认每 100ms 执行一次以确保切屏/切窗口后 Hint 及时更新，在控件较多的桌面（如 IDE、多标签浏览器）下可能产生短暂尖峰。
- **启动速度**：大多数现代设备下启动时间小于 1 秒。
- **后台线程**：少量轻量线程用于 UI 元素采集和键盘/鼠标事件钩子。

支持多屏环境常驻运行。

---

## 平台要求

| | Windows | macOS |
|---|---|---|
| **系统版本** | Windows 10+ | macOS 10.15+ |
| **权限** | 普通用户 | 辅助功能 + 输入监视 |
| **开机自启** | 注册表 | LaunchAgent |
| **托盘** | 系统托盘图标 | 菜单栏图标 |
| **UI 元素检测** | UI Automation (COM) | Accessibility API (AXUIElement) |
| **键盘钩子** | SetWindowsHookEx | CGEventTap |
| **键码体系** | Virtual Key Codes | CGKeyCodes |

---

## 安全性

Screen Buoy 完全开源，并通过多项安全检测：
- **无网络上传**：程序不会上传任何用户数据或遥测信息。
- **无后门/恶意代码**：全部源码可审计，官方发布包无任何后门。
- **杀毒扫描**（Windows）：官方 release 版已通过 Windows Defender、卡巴斯基、Virustotal 等主流杀毒软件检测，无报毒。
- **权限需求**：Windows 仅需普通用户权限。macOS 需要辅助功能和输入监视权限 —— 仅用于读取 UI 元素位置和捕获键盘事件。

[Virustotal 检测报告 (Windows)](https://www.virustotal.com/gui/file/9e29999b238e0d2b9f5e39affc1e5e7b41ff1008be3e2dfa4a3982071390dae1/detection)

你可自行用主流杀毒软件验证，或直接编译源码获得可信版本。

---

## 附录

- [Windows Virtual Key Codes](https://docs.microsoft.com/en-us/windows/win32/inputdev/virtual-key-codes)
- [macOS CGKeyCode 参考 (Events.h)](https://github.com/nicklockwood/iVersion/blob/master/Examples/Mac/iVersionMac/Events.h)
- [Windows UI Automation Element Control Types Ids](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-controltype-ids)
- [macOS Accessibility Roles](https://developer.apple.com/documentation/appkit/nsaccessibility/role)

---

## 参考项目

- [Fluent Search](https://www.fluentsearch.net/)
- [mousemaster](https://github.com/petoncle/mousemaster)

---
