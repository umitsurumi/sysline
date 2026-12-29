# sysline

English | [简体中文](README.zh-CN.md)

CPU, memory, used swap, and network download/upload rates in your tmux status bar. Each invocation samples the system, prints one line, and exits; tmux handles the refresh interval.

Example with all metrics and text labels:

```text
CPU  12% MEM  43% SWP   1.2G DOWN    1.2M/s UP   32.0K/s
```

Tested on macOS and Linux.

## Installation

Requires tmux. Download a prebuilt binary or build from source with Cargo.

### Prebuilt binaries (recommended)

Download the archive for your platform (and `SHA256SUMS` to verify) from [GitHub Releases](https://github.com/umitsurumi/sysline/releases):

| Platform | Architecture | Archive suffix |
| --- | --- | --- |
| macOS | Apple Silicon (`arm64`) | `aarch64-apple-darwin.tar.gz` |
| macOS | Intel (`x86_64`) | `x86_64-apple-darwin.tar.gz` |
| Linux | `x86_64` (static) | `x86_64-unknown-linux-musl.tar.gz` |
| Linux | `arm64` (static) | `aarch64-unknown-linux-musl.tar.gz` |

Extract the archive and place `sysline` in a directory on your `PATH` (or another fixed path such as `~/.local/bin`):

```sh
mkdir -p ~/.local/bin
tar -xzf sysline-v1.0.0-<target>.tar.gz
cp sysline-v1.0.0-<target>/sysline ~/.local/bin/sysline
~/.local/bin/sysline --version
```

### Build from source

Requires Rust (including Cargo). Download or clone this repository, then run from the repository directory:

```sh
cargo install --path . --locked
```

Cargo installs to `~/.cargo/bin/sysline` by default. The examples below assume `~/.cargo/bin/sysline`; replace the path if you installed a prebuilt binary to `~/.local/bin/sysline` or another location.

## Setup wizard

Run in an interactive terminal:

```sh
~/.cargo/bin/sysline configure
```

The wizard and `--help` use the first nonempty value from `LC_ALL` → `LC_MESSAGES` → `LANG` to select a language. Chinese locales, such as `zh_CN.UTF-8` and `zh_TW.UTF-8`, use Simplified Chinese. All other locales, including an unset locale, use English.

You can override the language for a single invocation:

```sh
LC_ALL=zh_CN.UTF-8 ~/.cargo/bin/sysline configure
LC_ALL=en_US.UTF-8 ~/.cargo/bin/sysline configure
```

Language selection affects the wizard and help text only; it is not stored in the configuration file.

The wizard walks through:

1. **Metrics:** CPU, memory, swap, and network download/upload rates. New configurations enable all four; at least one must remain enabled.
2. **Icons:** inspect the actual symbols before enabling them. Icons require a Nerd Font in your terminal. Keep text labels if you see boxes or overlapping symbols.
3. **Threshold colors:** enabled for new configurations. You can disable colors or change the yellow and red thresholds for CPU, memory, and swap.
4. **Network interface:** choose `0` to automatically select the primary physical interface, or select one interface by its number. This step is skipped when network metrics are disabled.

Press Enter to keep the displayed default, or enter `q` to cancel at any time. The wizard shows an example preview and a summary before saving. Enter `y` at the final confirmation to save; pressing Enter there cancels.

Running the wizard again loads your existing choices. Saved changes take effect on the next command invocation or tmux refresh. Cancelling or a failed save preserves the original configuration.

**You can also run without configuring anything.** With no configuration file, sysline shows CPU and memory using text labels without colors:

```text
CPU  12% MEM  43%
```

## tmux integration

If you already have a status bar configuration, add `#(~/.cargo/bin/sysline)` to your existing `status-right`. Here is a complete example with the date and time for `~/.tmux.conf`:

```tmux
set -g status-interval 2
set -g status-right-length 80
set -g status-right '#(~/.cargo/bin/sysline)  %H:%M %d-%b-%y'
```

Reload the configuration from an existing tmux session:

```sh
tmux source-file ~/.tmux.conf
```

CPU and network metrics share a sampling window of about one second, so the status segment may be briefly empty when first loaded. All metrics with text labels occupy 56 columns, or 73 columns including the date and time above. On narrow terminals, use the wizard to disable some metrics.

## Manual configuration

The default path is `~/.config/sysline/config.toml`. If `XDG_CONFIG_HOME` is set and nonempty, sysline uses `$XDG_CONFIG_HOME/sysline/config.toml` instead. The environment variable must contain an absolute path.

This configuration enables all metrics, text labels, and the default color thresholds:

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

CPU and memory thresholds are percentages from 0 to 100. Swap thresholds are nonnegative, finite values in GiB. Yellow must be less than red; reaching either threshold activates that color. Network rates do not have color thresholds.

To select an interface manually, replace the `[network]` section above with the following. Change `en0` to an interface name from your machine; the wizard lists available interfaces.

```toml
[network]
mode = "manual"
interface = "en0"
```

Automatic mode measures only the selected primary physical interface. When a VPN is active, it tries to find the underlying physical interface rather than adding traffic from multiple interfaces. If selection fails, network values show `--`. A missing manually selected interface also shows `--`; sysline does not silently switch to another interface.

## Metrics and troubleshooting

| Label | Meaning |
| --- | --- |
| `CPU` | Overall CPU usage, from 0 to 100% |
| `MEM` | Used physical memory as a percentage |
| `SWP` | Used swap; `G` means GiB (1024³ bytes), shown to one decimal place |
| `DOWN` / `UP` | Download / upload rates on the selected interface; `B/s`, `K/s`, `M/s`, and `G/s` use multiples of 1024 bytes per second |

- Unavailable readings show `--`; other metrics continue to work. Valid zero values remain visible.
- An unreadable or invalid configuration produces a diagnostic on standard error and falls back to the CPU/MEM defaults. The original file is preserved; rerun the wizard to repair it.
- With colors enabled, running the status command directly may print markers such as `#[fg=yellow]`. These are styles for tmux to interpret. The wizard preview uses terminal colors.
- The wizard requires interactive terminal input and output; piping input or redirecting output to a file is not supported. Use the plain `sysline` command in your tmux configuration.

## License

Licensed under the [MIT License](LICENSE).
