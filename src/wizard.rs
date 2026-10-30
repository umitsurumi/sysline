use crate::{
    config::{self, Config, Network, NetworkMode, Threshold},
    format, network,
};
use std::io::{self, BufRead, IsTerminal, Write};

pub fn run() -> Result<(), String> {
    if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
        return Err("configure 需要标准输入和输出均为交互终端".to_string());
    }
    let path = config::path()?;
    let initial = match config::read(&path) {
        Ok(Some(config)) => config,
        Ok(None) => Config::new_configuration(),
        Err(error) => {
            eprintln!("已有配置无法读取：{error}\n将从默认值重新配置，确认保存前原文件保持不变。");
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
    match collect(&mut input, &mut output, initial, &interfaces) {
        Ok(config) => {
            config::save(&path, &config)?;
            writeln!(
                output,
                "已保存到 {}，下次状态栏刷新即生效。",
                path.display()
            )
            .map_err(|error| error.to_string())?;
        }
        Err(error) if error.kind() == io::ErrorKind::Interrupted => {
            writeln!(output, "已取消，配置未更改。").map_err(|error| error.to_string())?;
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
) -> io::Result<Config> {
    writeln!(
        output,
        "sysline 配置向导\n回车保留方括号中的选择；输入 q 可随时取消。"
    )?;
    writeln!(
        output,
        "Swap 的 G 表示 GiB；网络以字节每秒显示，B/K/M/G 按 1024 换算。"
    )?;
    loop {
        config.display.cpu = yes_no(input, output, "显示 CPU", config.display.cpu)?;
        config.display.memory = yes_no(input, output, "显示内存", config.display.memory)?;
        config.display.swap = yes_no(input, output, "显示 Swap", config.display.swap)?;
        config.display.network = yes_no(input, output, "显示网络上下行", config.display.network)?;
        if config.display.cpu
            || config.display.memory
            || config.display.swap
            || config.display.network
        {
            break;
        }
        writeln!(output, "至少选择一个指标，请重新选择。")?;
    }
    writeln!(
        output,
        "请查看实际图标及间距：\nCPU: X{}X  MEM: X{}X  SWP: X{}X\nDOWN: X{}X  UP: X{}X",
        format::CPU_ICON,
        format::MEMORY_ICON,
        format::SWAP_ICON,
        format::DOWNLOAD_ICON,
        format::UPLOAD_ICON
    )?;
    config.style.icons = yes_no(
        input,
        output,
        "图标是否清晰，且没有方块或重叠",
        config.style.icons,
    )?;
    config.style.colors = yes_no(input, output, "启用阈值变色", config.style.colors)?;
    if config.style.colors {
        show_thresholds(output, &config)?;
    }
    if config.style.colors && yes_no(input, output, "调整黄色和红色阈值", false)? {
        for (enabled, label, thresholds, maximum) in [
            (
                config.display.cpu,
                "CPU (%)",
                &mut config.style.cpu,
                Some(100.0),
            ),
            (
                config.display.memory,
                "内存 (%)",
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
                edit_threshold(input, output, label, thresholds, maximum)?;
            }
        }
    }
    if config.display.network {
        writeln!(output, "网络接口：\n0. 自动选择主要物理接口")?;
        for (index, name) in interfaces.iter().enumerate() {
            writeln!(
                output,
                "{}. {}{}",
                index + 1,
                name,
                if network::is_virtual(name) {
                    "（虚拟/回环）"
                } else {
                    ""
                }
            )?;
        }
        let current = if config.network.mode == NetworkMode::Auto {
            "自动"
        } else {
            config.network.interface.as_deref().unwrap_or("未指定")
        };
        loop {
            let answer = line(
                input,
                output,
                &format!("选择网卡编号 [回车保留 {current}]："),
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
                _ => writeln!(output, "请输入列表中的网卡编号，或 0 使用自动模式。")?,
            }
        }
    }
    config.validate().map_err(io::Error::other)?;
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
        "示例预览（示例数值）：\n{}",
        format::format_preview(&config, &examples)
    )?;
    writeln!(
        output,
        "标签：{}；颜色：{}。",
        if config.style.icons {
            "图标"
        } else {
            "文字"
        },
        if config.style.colors {
            "开启"
        } else {
            "关闭"
        }
    )?;
    if config.style.colors {
        show_thresholds(output, &config)?;
    }
    if config.display.network {
        match config.network.mode {
            NetworkMode::Auto => writeln!(output, "网络接口：自动（主要物理接口）")?,
            NetworkMode::Manual => writeln!(
                output,
                "网络接口：手动 {}",
                config.network.interface.as_deref().unwrap_or("未指定")
            )?,
        }
    }
    if !yes_no(input, output, "确认保存配置", false)? {
        return Err(cancelled());
    }
    Ok(config)
}

fn show_thresholds(output: &mut impl Write, config: &Config) -> io::Result<()> {
    writeln!(output, "当前阈值：")?;
    for (enabled, label, threshold, unit) in [
        (config.display.cpu, "CPU", &config.style.cpu, "%"),
        (config.display.memory, "内存", &config.style.memory, "%"),
        (config.display.swap, "Swap", &config.style.swap, " GiB"),
    ] {
        if enabled {
            writeln!(
                output,
                "{label}：黄 {} / 红 {}{unit}",
                threshold.yellow, threshold.red
            )?;
        }
    }
    Ok(())
}

fn cancelled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "配置已取消")
}

fn line(input: &mut impl BufRead, output: &mut impl Write, prompt: &str) -> io::Result<String> {
    write!(output, "{prompt}")?;
    output.flush()?;
    let mut answer = String::new();
    if input.read_line(&mut answer)? == 0 {
        return Err(cancelled());
    }
    let answer = answer.trim();
    if answer.eq_ignore_ascii_case("q") {
        return Err(cancelled());
    }
    Ok(answer.to_string())
}

fn yes_no(
    input: &mut impl BufRead,
    output: &mut impl Write,
    question: &str,
    default: bool,
) -> io::Result<bool> {
    loop {
        let answer = line(
            input,
            output,
            &format!("{question} [{}]：", if default { "Y/n" } else { "y/N" }),
        )?;
        match answer.to_lowercase().as_str() {
            "" => return Ok(default),
            "y" | "yes" | "是" => return Ok(true),
            "n" | "no" | "否" => return Ok(false),
            _ => writeln!(output, "请输入 y 或 n；输入 q 取消。")?,
        }
    }
}

fn number(
    input: &mut impl BufRead,
    output: &mut impl Write,
    prompt: &str,
    default: f64,
) -> io::Result<f64> {
    loop {
        let answer = line(input, output, &format!("{prompt} [{default}]："))?;
        if answer.is_empty() {
            return Ok(default);
        }
        match answer.parse() {
            Ok(value) => return Ok(value),
            Err(_) => writeln!(output, "请输入数值，或回车保留当前值。")?,
        }
    }
}

fn edit_threshold(
    input: &mut impl BufRead,
    output: &mut impl Write,
    label: &str,
    threshold: &mut Threshold,
    maximum: Option<f64>,
) -> io::Result<()> {
    loop {
        let yellow = number(
            input,
            output,
            &format!("{label} 黄色阈值"),
            threshold.yellow,
        )?;
        let red = number(input, output, &format!("{label} 红色阈值"), threshold.red)?;
        let candidate = Threshold { yellow, red };
        match candidate.validate(maximum) {
            Ok(()) => {
                *threshold = candidate;
                return Ok(());
            }
            Err(error) => writeln!(output, "阈值无效：{error}，请重新输入。")?,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    #[test]
    fn new_configuration_can_accept_defaults_and_explicitly_confirm_save() {
        let mut input = Cursor::new("\n\n\n\nn\n\nn\n0\ny\n");
        let mut output = Vec::new();
        let config = super::collect(
            &mut input,
            &mut output,
            crate::config::Config::new_configuration(),
            &["en0".to_string()],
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
        assert!(preview.contains("示例预览"));
        assert!(preview.contains("CPU：黄 70 / 红 90%"));
        assert!(preview.contains("内存：黄 80 / 红 90%"));
        assert!(preview.contains("Swap：黄 1 / 红 4 GiB"));
        assert!(preview.contains("\x1b[33m"));
        assert!(!preview.contains("#["));
    }

    #[test]
    fn existing_values_are_prefilled_and_cancellation_never_yields_a_configuration() {
        let mut initial = crate::config::Config::default();
        initial.display.cpu = false;
        initial.display.swap = true;
        let answers = ["", "", "", "", "", "", "y"].join("\n") + "\n";
        let mut output = Vec::new();
        let configured =
            super::collect(&mut Cursor::new(answers), &mut output, initial.clone(), &[]).unwrap();
        assert_eq!(configured, initial);
        assert!(
            String::from_utf8(output)
                .unwrap()
                .contains("显示 CPU [y/N]")
        );
        for answer in ["q\n", "", "\n\n\n\n\n\nn\n"] {
            let result = super::collect(
                &mut Cursor::new(answer),
                &mut Vec::new(),
                initial.clone(),
                &[],
            );
            assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
        }
    }

    #[test]
    fn all_disabled_is_retried_and_only_selected_metrics_survive() {
        let answers = ["n", "n", "n", "n", "y", "n", "n", "n", "n", "n", "y"].join("\n") + "\n";
        let mut output = Vec::new();
        let configured = super::collect(
            &mut Cursor::new(answers),
            &mut output,
            crate::config::Config::new_configuration(),
            &[],
        )
        .unwrap();
        assert!(configured.display.cpu);
        assert!(
            !configured.display.memory && !configured.display.swap && !configured.display.network
        );
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("至少选择一个指标"));
        assert!(!output.contains("选择网卡编号"));
    }

    #[test]
    fn threshold_and_interface_errors_can_be_corrected_without_restarting() {
        let answers = [
            "", "", "", "", "y", "y", "y", "abc", "80", "70", "60", "90", "75", "95", "2", "6",
            "99", "2", "y",
        ]
        .join("\n")
            + "\n";
        let mut output = Vec::new();
        let configured = super::collect(
            &mut Cursor::new(answers),
            &mut output,
            crate::config::Config::new_configuration(),
            &["en0".to_string(), "utun3".to_string()],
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
            output.contains("请输入数值")
                && output.contains("阈值无效")
                && output.contains("请输入列表中的网卡编号")
        );
        assert!(output.contains("utun3（虚拟/回环）"));
        assert!(output.contains("X \u{f4bc} X"));
        assert!(output.contains("网络接口：手动 utun3"));
        assert!(output.contains("CPU：黄 60 / 红 90%"));
    }
}
