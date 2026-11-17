use crate::{
    config::{self, Config, Network, NetworkMode, Threshold},
    format,
    language::Language,
    network,
};
use std::io::{self, BufRead, IsTerminal, Write};

pub fn run(language: Language) -> Result<(), String> {
    if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
        return Err(language
            .text(
                "configure requires interactive terminal input and output",
                "configure 需要标准输入和输出均为交互终端",
            )
            .to_string());
    }
    let path = config::path().map_err(|error| {
        format!(
            "{}: {error}",
            language.text("Cannot locate configuration", "无法确定配置路径")
        )
    })?;
    let initial = match config::read(&path) {
        Ok(Some(config)) => config,
        Ok(None) => Config::new_configuration(),
        Err(error) => {
            eprintln!(
                "{} {error}\n{}",
                language.text("Cannot read existing configuration:", "已有配置无法读取："),
                language.text(
                    "Starting with defaults. The original file will remain unchanged until you confirm saving.",
                    "将从默认值重新配置，确认保存前原文件保持不变。",
                )
            );
            Config::new_configuration()
        }
    };
    let mut interfaces: Vec<_> = sysinfo::Networks::new_with_refreshed_list()
        .keys()
        .cloned()
        .collect();
    interfaces.sort();
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    match collect(&mut input, &mut output, initial, &interfaces, language) {
        Ok(config) => {
            config::save(&path, &config).map_err(|error| {
                format!(
                    "{}: {error}",
                    language.text("Could not save configuration", "保存配置失败")
                )
            })?;
            writeln!(
                output,
                "{} {}\n{}",
                language.text("Saved to", "已保存到"),
                path.display(),
                language.text(
                    "Changes take effect on the next status bar refresh.",
                    "下次状态栏刷新即生效。",
                )
            )
            .map_err(|error| error.to_string())?;
        }
        Err(error) if error.kind() == io::ErrorKind::Interrupted => {
            writeln!(
                output,
                "{}",
                language.text(
                    "Cancelled. Configuration unchanged.",
                    "已取消，配置未更改。"
                )
            )
            .map_err(|error| error.to_string())?;
        }
        Err(error) => return Err(error.to_string()),
    }
    Ok(())
}

pub fn collect(
    input: &mut impl BufRead,
    output: &mut impl Write,
    mut config: Config,
    interfaces: &[String],
    language: Language,
) -> io::Result<Config> {
    writeln!(
        output,
        "{}",
        language.text(
            "sysline setup wizard\nPress Enter to keep the choice in brackets; enter q to cancel at any time.",
            "sysline 配置向导\n回车保留方括号中的选择；输入 q 可随时取消。",
        )
    )?;
    writeln!(
        output,
        "{}",
        language.text(
            "Swap G means GiB; network rates are bytes per second, with B/K/M/G scaled by 1024.",
            "Swap 的 G 表示 GiB；网络以字节每秒显示，B/K/M/G 按 1024 换算。",
        )
    )?;
    loop {
        config.display.cpu = yes_no(
            input,
            output,
            language.text("Show CPU", "显示 CPU"),
            config.display.cpu,
            language,
        )?;
        config.display.memory = yes_no(
            input,
            output,
            language.text("Show memory", "显示内存"),
            config.display.memory,
            language,
        )?;
        config.display.swap = yes_no(
            input,
            output,
            language.text("Show Swap", "显示 Swap"),
            config.display.swap,
            language,
        )?;
        config.display.network = yes_no(
            input,
            output,
            language.text("Show download/upload rates", "显示网络上下行"),
            config.display.network,
            language,
        )?;
        if config.display.cpu
            || config.display.memory
            || config.display.swap
            || config.display.network
        {
            break;
        }
        writeln!(
            output,
            "{}",
            language.text(
                "Select at least one metric. Please try again.",
                "至少选择一个指标，请重新选择。",
            )
        )?;
    }
    writeln!(
        output,
        "{}\nCPU: X{}X  MEM: X{}X  SWP: X{}X\nDOWN: X{}X  UP: X{}X",
        language.text(
            "Check the actual icons and spacing:",
            "请查看实际图标及间距："
        ),
        format::CPU_ICON,
        format::MEMORY_ICON,
        format::SWAP_ICON,
        format::DOWNLOAD_ICON,
        format::UPLOAD_ICON
    )?;
    config.style.icons = yes_no(
        input,
        output,
        language.text(
            "Are the icons clear, without boxes or overlap",
            "图标是否清晰，且没有方块或重叠",
        ),
        config.style.icons,
        language,
    )?;
    config.style.colors = yes_no(
        input,
        output,
        language.text("Enable threshold colors", "启用阈值变色"),
        config.style.colors,
        language,
    )?;
    if config.style.colors {
        show_thresholds(output, &config, language)?;
    }
    if config.style.colors
        && yes_no(
            input,
            output,
            language.text("Adjust yellow and red thresholds", "调整黄色和红色阈值"),
            false,
            language,
        )?
    {
        for (enabled, label, thresholds, maximum) in [
            (
                config.display.cpu,
                "CPU (%)",
                &mut config.style.cpu,
                Some(100.0),
            ),
            (
                config.display.memory,
                language.text("Memory (%)", "内存 (%)"),
                &mut config.style.memory,
                Some(100.0),
            ),
            (
                config.display.swap,
                "Swap (GiB)",
                &mut config.style.swap,
                None,
            ),
        ] {
            if enabled {
                edit_threshold(input, output, label, thresholds, maximum, language)?;
            }
        }
    }
    if config.display.network {
        writeln!(
            output,
            "{}",
            language.text(
                "Network interface:\n0. Automatically select the primary physical interface",
                "网络接口：\n0. 自动选择主要物理接口",
            )
        )?;
        for (index, name) in interfaces.iter().enumerate() {
            writeln!(
                output,
                "{}. {}{}",
                index + 1,
                name,
                if network::is_virtual(name) {
                    language.text(" (virtual/loopback)", "（虚拟/回环）")
                } else {
                    ""
                }
            )?;
        }
        let current = if config.network.mode == NetworkMode::Auto {
            language.text("automatic", "自动")
        } else {
            config
                .network
                .interface
                .as_deref()
                .unwrap_or(language.text("unspecified", "未指定"))
        };
        loop {
            let answer = line(
                input,
                output,
                &format!(
                    "{} {current}]{}",
                    language.text(
                        "Select interface number [Enter to keep:",
                        "选择网卡编号 [回车保留"
                    ),
                    language.text(": ", "：")
                ),
                language,
            )?;
            if answer.is_empty() {
                break;
            }
            match answer.parse::<usize>() {
                Ok(0) => {
                    config.network = Network::default();
                    break;
                }
                Ok(index) if index <= interfaces.len() => {
                    config.network = Network {
                        mode: NetworkMode::Manual,
                        interface: Some(interfaces[index - 1].clone()),
                    };
                    break;
                }
                _ => writeln!(
                    output,
                    "{}",
                    language.text(
                        "Enter an interface number from the list, or 0 for automatic selection.",
                        "请输入列表中的网卡编号，或 0 使用自动模式。",
                    )
                )?,
            }
        }
    }
    config.validate().map_err(|error| {
        io::Error::other(format!(
            "{}: {error}",
            language.text("Invalid configuration", "配置无效")
        ))
    })?;
    let examples = crate::sample::Samples {
        cpu: Some(72.0),
        memory: Some(92.0),
        swap: Some(4_509_715_661),
        network: Some(network::NetworkRate {
            download: 1_310_720.0,
            upload: 32_768.0,
        }),
    };
    writeln!(
        output,
        "{}\n{}",
        language.text("Preview (example values):", "示例预览（示例数值）："),
        format::format_preview(&config, &examples)
    )?;
    writeln!(
        output,
        "{}{}{}{}{}",
        language.text("Labels: ", "标签："),
        if config.style.icons {
            language.text("icons", "图标")
        } else {
            language.text("text", "文字")
        },
        language.text("; colors: ", "；颜色："),
        if config.style.colors {
            language.text("on", "开启")
        } else {
            language.text("off", "关闭")
        },
        language.text(".", "。")
    )?;
    if config.style.colors {
        show_thresholds(output, &config, language)?;
    }
    if config.display.network {
        match config.network.mode {
            NetworkMode::Auto => writeln!(
                output,
                "{}",
                language.text(
                    "Network interface: automatic (primary physical interface)",
                    "网络接口：自动（主要物理接口）"
                )
            )?,
            NetworkMode::Manual => writeln!(
                output,
                "{} {}",
                language.text("Network interface: manual", "网络接口：手动"),
                config
                    .network
                    .interface
                    .as_deref()
                    .unwrap_or(language.text("unspecified", "未指定"))
            )?,
        }
    }
    if !yes_no(
        input,
        output,
        language.text("Save configuration", "确认保存配置"),
        false,
        language,
    )? {
        return Err(cancelled(language));
    }
    Ok(config)
}

fn show_thresholds(output: &mut impl Write, config: &Config, language: Language) -> io::Result<()> {
    writeln!(
        output,
        "{}",
        language.text("Current thresholds:", "当前阈值：")
    )?;
    for (enabled, label, threshold, unit) in [
        (config.display.cpu, "CPU", &config.style.cpu, "%"),
        (
            config.display.memory,
            language.text("Memory", "内存"),
            &config.style.memory,
            "%",
        ),
        (config.display.swap, "Swap", &config.style.swap, " GiB"),
    ] {
        if enabled {
            writeln!(
                output,
                "{label}{}{} {} / {} {}{unit}",
                language.text(": ", "："),
                language.text("yellow", "黄"),
                threshold.yellow,
                language.text("red", "红"),
                threshold.red
            )?;
        }
    }
    Ok(())
}

fn cancelled(language: Language) -> io::Error {
    io::Error::new(
        io::ErrorKind::Interrupted,
        language.text("Configuration cancelled", "配置已取消"),
    )
}

fn line(
    input: &mut impl BufRead,
    output: &mut impl Write,
    prompt: &str,
    language: Language,
) -> io::Result<String> {
    write!(output, "{prompt}")?;
    output.flush()?;
    let mut answer = String::new();
    if input.read_line(&mut answer)? == 0 {
        return Err(cancelled(language));
    }
    let answer = answer.trim();
    if answer.eq_ignore_ascii_case("q") {
        return Err(cancelled(language));
    }
    Ok(answer.to_string())
}

fn yes_no(
    input: &mut impl BufRead,
    output: &mut impl Write,
    question: &str,
    default: bool,
    language: Language,
) -> io::Result<bool> {
    loop {
        let answer = line(
            input,
            output,
            &format!(
                "{question} [{}]{}",
                if default { "Y/n" } else { "y/N" },
                language.text(": ", "：")
            ),
            language,
        )?;
        match answer.to_lowercase().as_str() {
            "" => return Ok(default),
            "y" | "yes" | "是" => return Ok(true),
            "n" | "no" | "否" => return Ok(false),
            _ => writeln!(
                output,
                "{}",
                language.text(
                    "Enter y or n; enter q to cancel.",
                    "请输入 y 或 n；输入 q 取消。"
                )
            )?,
        }
    }
}

fn number(
    input: &mut impl BufRead,
    output: &mut impl Write,
    prompt: &str,
    default: f64,
    language: Language,
) -> io::Result<f64> {
    loop {
        let answer = line(
            input,
            output,
            &format!("{prompt} [{default}]{}", language.text(": ", "：")),
            language,
        )?;
        if answer.is_empty() {
            return Ok(default);
        }
        match answer.parse() {
            Ok(value) => return Ok(value),
            Err(_) => writeln!(
                output,
                "{}",
                language.text(
                    "Enter a number, or press Enter to keep the current value.",
                    "请输入数值，或回车保留当前值。"
                )
            )?,
        }
    }
}

fn edit_threshold(
    input: &mut impl BufRead,
    output: &mut impl Write,
    label: &str,
    threshold: &mut Threshold,
    maximum: Option<f64>,
    language: Language,
) -> io::Result<()> {
    loop {
        let yellow = number(
            input,
            output,
            &format!("{label} {}", language.text("yellow threshold", "黄色阈值")),
            threshold.yellow,
            language,
        )?;
        let red = number(
            input,
            output,
            &format!("{label} {}", language.text("red threshold", "红色阈值")),
            threshold.red,
            language,
        )?;
        let candidate = Threshold { yellow, red };
        match candidate.validate(maximum) {
            Ok(()) => {
                *threshold = candidate;
                return Ok(());
            }
            Err(_) => writeln!(
                output,
                "{}",
                if maximum.is_some() {
                    language.text("Invalid thresholds: use finite numbers with 0 <= yellow < red <= 100. Please try again.", "阈值无效：须为有限数值，且 0 ≤ 黄色阈值 < 红色阈值 ≤ 100，请重新输入。")
                } else {
                    language.text("Invalid thresholds: use finite, nonnegative numbers with yellow < red. Please try again.", "阈值无效：须为非负有限数值，且黄色阈值小于红色阈值，请重新输入。")
                }
            )?,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::language::Language::{Chinese, English};
    use std::io::Cursor;

    #[test]
    fn new_configuration_can_accept_defaults_and_explicitly_confirm_save() {
        for language in [English, Chinese] {
            let mut input = Cursor::new("\n\n\n\nn\n\nn\n0\ny\n");
            let mut output = Vec::new();
            let config = super::collect(
                &mut input,
                &mut output,
                crate::config::Config::new_configuration(),
                &["en0".to_string()],
                language,
            )
            .unwrap();
            assert!(
                config.display.cpu
                    && config.display.memory
                    && config.display.swap
                    && config.display.network
            );
            assert!(config.style.colors && !config.style.icons);
            assert_eq!(config.network.mode, crate::config::NetworkMode::Auto);
            let preview = String::from_utf8(output).unwrap();
            assert!(preview.contains(language.text("Preview (example values)", "示例预览")));
            assert!(
                preview.contains(language.text("CPU: yellow 70 / red 90%", "CPU：黄 70 / 红 90%"))
            );
            assert!(
                preview
                    .contains(language.text("Memory: yellow 80 / red 90%", "内存：黄 80 / 红 90%"))
            );
            assert!(
                preview
                    .contains(language.text("Swap: yellow 1 / red 4 GiB", "Swap：黄 1 / 红 4 GiB"))
            );
            assert!(preview.contains("\x1b[33m"));
            assert!(!preview.contains("#["));
        }
    }

    #[test]
    fn existing_values_are_prefilled_and_cancellation_never_yields_a_configuration() {
        for language in [English, Chinese] {
            let mut initial = crate::config::Config::default();
            initial.display.cpu = false;
            initial.display.swap = true;
            let answers = ["", "", "", "", "", "", "y"].join("\n") + "\n";
            let mut output = Vec::new();
            let configured = super::collect(
                &mut Cursor::new(answers),
                &mut output,
                initial.clone(),
                &[],
                language,
            )
            .unwrap();
            assert_eq!(configured, initial);
            assert!(
                String::from_utf8(output)
                    .unwrap()
                    .contains(language.text("Show CPU [y/N]", "显示 CPU [y/N]"))
            );
            for answer in ["q\n", "", "\n\n\n\n\n\nn\n"] {
                let result = super::collect(
                    &mut Cursor::new(answer),
                    &mut Vec::new(),
                    initial.clone(),
                    &[],
                    language,
                );
                assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
            }
        }
    }

    #[test]
    fn all_disabled_is_retried_and_only_selected_metrics_survive() {
        for language in [English, Chinese] {
            let answers = ["n", "n", "n", "n", "y", "n", "n", "n", "n", "n", "y"].join("\n") + "\n";
            let mut output = Vec::new();
            let configured = super::collect(
                &mut Cursor::new(answers),
                &mut output,
                crate::config::Config::new_configuration(),
                &[],
                language,
            )
            .unwrap();
            assert!(configured.display.cpu);
            assert!(
                !configured.display.memory
                    && !configured.display.swap
                    && !configured.display.network
            );
            let output = String::from_utf8(output).unwrap();
            assert!(
                output.contains(language.text("Select at least one metric", "至少选择一个指标"))
            );
            assert!(!output.contains(language.text("Select interface number", "选择网卡编号")));
        }
    }

    #[test]
    fn threshold_and_interface_errors_can_be_corrected_without_restarting() {
        for language in [English, Chinese] {
            let answers = [
                "maybe", "", "", "", "", "y", "y", "y", "abc", "80", "70", "60", "90", "75", "95",
                "2", "6", "99", "2", "y",
            ]
            .join("\n")
                + "\n";
            let mut output = Vec::new();
            let configured = super::collect(
                &mut Cursor::new(answers),
                &mut output,
                crate::config::Config::new_configuration(),
                &["en0".to_string(), "utun3".to_string()],
                language,
            )
            .unwrap();
            assert!(configured.style.icons && configured.style.colors);
            assert_eq!(configured.style.cpu.yellow, 60.0);
            assert_eq!(configured.style.memory.red, 95.0);
            assert_eq!(configured.style.swap.red, 6.0);
            assert_eq!(configured.network.mode, crate::config::NetworkMode::Manual);
            assert_eq!(configured.network.interface.as_deref(), Some("utun3"));
            let output = String::from_utf8(output).unwrap();
            assert!(
                output.contains(language.text("Enter a number", "请输入数值"))
                    && output.contains(language.text("Invalid thresholds", "阈值无效"))
                    && output.contains(
                        language.text("Enter an interface number", "请输入列表中的网卡编号")
                    )
            );
            assert!(output.contains(language.text("Enter y or n", "请输入 y 或 n")));
            assert!(
                output.contains(language.text("utun3 (virtual/loopback)", "utun3（虚拟/回环）"))
            );
            assert!(output.contains("X \u{f4bc} X"));
            assert!(output.contains(
                language.text("Network interface: manual utun3", "网络接口：手动 utun3")
            ));
            assert!(
                output.contains(language.text("CPU: yellow 60 / red 90%", "CPU：黄 60 / 红 90%"))
            );
            if language == English {
                assert!(
                    !output
                        .chars()
                        .any(|character| ('\u{4e00}'..='\u{9fff}').contains(&character)),
                    "{output}"
                );
            }
        }
    }
}
