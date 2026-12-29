# sysline

[English](README.md) | 简体中文

在 tmux 状态栏显示 CPU、内存、Swap 已用容量和网络上下行速率。每次运行采样一次，输出一行后退出，由 tmux 定时刷新。

全项文字显示示例：

```text
CPU  12% MEM  43% SWP   1.2G DOWN    1.2M/s UP   32.0K/s
```

已在 macOS 和 Linux 实机验证。

## 安装

需要 tmux。可以直接下载预编译程序，或用 Cargo 从源码编译。

### 预编译程序（推荐）

从 [GitHub Releases](https://github.com/umitsurumi/sysline/releases) 下载对应平台的压缩包（以及用于校验的 `SHA256SUMS`）：

| 平台 | 架构 | 压缩包后缀 |
| --- | --- | --- |
| macOS | Apple Silicon (`arm64`) | `aarch64-apple-darwin.tar.gz` |
| macOS | Intel (`x86_64`) | `x86_64-apple-darwin.tar.gz` |
| Linux | `x86_64`（静态链接） | `x86_64-unknown-linux-musl.tar.gz` |
| Linux | `arm64`（静态链接） | `aarch64-unknown-linux-musl.tar.gz` |

解压后将 `sysline` 放到 `PATH` 中的目录（或任意固定路径，例如 `~/.local/bin`）：

```sh
mkdir -p ~/.local/bin
tar -xzf sysline-v1.0.0-<target>.tar.gz
cp sysline-v1.0.0-<target>/sysline ~/.local/bin/sysline
~/.local/bin/sysline --version
```

### 从源码编译

需要 Rust（含 Cargo）。下载或克隆本仓库后，在仓库目录运行：

```sh
cargo install --path . --locked
```

Cargo 默认安装到 `~/.cargo/bin/sysline`。下文命令按 `~/.cargo/bin/sysline` 举例；如果将预编译程序安装到了 `~/.local/bin/sysline` 或其他目录，请替换为实际路径。

## 配置向导

在交互终端运行：

```sh
~/.cargo/bin/sysline configure
```

向导和 `--help` 按 `LC_ALL` → `LC_MESSAGES` → `LANG` 的优先级，使用第一个非空值选择语言：中文语言环境（如 `zh_CN.UTF-8`、`zh_TW.UTF-8`）显示简体中文，其余或未设置时显示英文。

也可以为单次运行指定语言：

```sh
LC_ALL=zh_CN.UTF-8 ~/.cargo/bin/sysline configure
LC_ALL=en_US.UTF-8 ~/.cargo/bin/sysline configure
```

语言只影响向导和帮助信息，不写入配置文件。

按提示依次选择：

1. **显示指标**：CPU、内存、Swap、网络上下行，至少保留一项。新建配置默认四项全开。
2. **图标**：查看实际符号，确认清晰、没有方块或重叠后再启用。图标需要终端使用 Nerd Font，也可以一直使用文字标签。
3. **阈值变色**：新建配置默认开启，可关闭或修改 CPU、内存和 Swap 的黄色、红色阈值。
4. **网络接口**：选 `0` 自动寻找主要物理接口，或按列表编号指定一个网卡。关闭网络指标后会跳过这一步。

回车保留提示中的默认值；输入 `q` 随时取消。最后会显示示例预览和配置摘要，只有在“确认保存配置”时输入 `y` 才会保存，直接回车会取消。

重新运行向导会带入已有配置。保存后，下一次普通命令或 tmux 刷新就会读取新配置，无需重启；取消或保存失败会保留原配置。

**不运行向导也可以使用**：没有配置文件时，只显示 CPU 和内存，使用文字标签、不变色：

```text
CPU  12% MEM  43%
```

## 接入 tmux

已有状态栏配置时，将 `#(~/.cargo/bin/sysline)` 加入原有 `status-right`。下面是一份包含日期时间的完整示例，写入 `~/.tmux.conf`：

```tmux
set -g status-interval 2
set -g status-right-length 80
set -g status-right '#(~/.cargo/bin/sysline)  %H:%M %d-%b-%y'
```

在已有 tmux 会话中重新加载：

```sh
tmux source-file ~/.tmux.conf
```

CPU 和网络共用约 1 秒的采样窗口；首次加载时，状态栏可能短暂为空。四项全开的文字输出为 56 列，加上示例日期时间为 73 列；窄终端可以通过向导关闭部分指标。

## 手动编辑配置

默认路径为 `~/.config/sysline/config.toml`。如果设置了非空的 `XDG_CONFIG_HOME`，则使用 `$XDG_CONFIG_HOME/sysline/config.toml`；该环境变量必须是绝对路径。

下面的配置开启全部指标、使用文字标签，并采用默认变色阈值：

```toml
[display]
cpu = true
memory = true
swap = true
network = true

[style]
icons = false
colors = true

[style.cpu]
yellow = 70.0
red = 90.0

[style.memory]
yellow = 80.0
red = 90.0

[style.swap]
yellow = 1.0
red = 4.0

[network]
mode = "auto"
```

CPU、内存阈值的单位是百分比，范围为 0–100；Swap 阈值的单位是 GiB，须为非负有限数值。黄色阈值必须小于红色阈值，达到对应阈值即变色。网络不设置变色阈值。

手动指定网卡时，将上面的 `[network]` 段替换为以下内容，并把 `en0` 改为本机接口名（可在向导中查看）：

```toml
[network]
mode = "manual"
interface = "en0"
```

自动模式只统计选中的主要物理接口，遇到 VPN 时尝试寻找其承载接口，不合计所有网卡。无法确定接口时显示 `--`；手动指定的接口不存在时也显示 `--`，不会自动改选其他网卡。

## 指标与排错

| 标签 | 含义 |
| --- | --- |
| `CPU` | 整机 CPU 使用率，范围 0–100% |
| `MEM` | 已使用物理内存的百分比 |
| `SWP` | 已使用的 Swap 容量；`G` 表示 GiB（1024³ 字节），保留一位小数 |
| `DOWN` / `UP` | 所选接口的下载 / 上传速率；`B/s`、`K/s`、`M/s`、`G/s` 按 1024 换算，单位是字节每秒 |

- 某项无法采样时显示 `--`，其他指标照常输出；零值会正常显示。
- 配置损坏或读取失败时，程序向标准错误输出原因，并回退到 CPU/MEM 默认显示；原配置文件保持不变。可以重新运行向导修复。
- 开启变色后，直接运行普通命令可能看到 `#[fg=yellow]` 等标记，这是供 tmux 解析的样式；向导预览会显示终端颜色。
- 向导要求标准输入和输出都是交互终端，不支持通过管道输入或将输出重定向到文件。tmux 配置中调用普通 `sysline` 即可。

## 许可证

采用 [MIT 许可证](LICENSE)。
