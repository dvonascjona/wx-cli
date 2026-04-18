use anyhow::{bail, Context, Result};
use std::path::PathBuf;
use std::process::Command;

use crate::ipc::Request;
use super::transport;

pub fn cmd_report(output: String, title: String, open: bool) -> Result<()> {
    // 1. 从 daemon 获取解密后的 favorite.db 路径
    let resp = transport::send(Request::FavDbPath)?;
    if !resp.ok {
        bail!(
            "获取 favorite.db 失败: {}",
            resp.error.unwrap_or_else(|| "未知错误".into())
        );
    }
    let db_path = resp.data
        .get("path")
        .and_then(|v| v.as_str())
        .context("daemon 响应缺少 path 字段")?
        .to_string();

    // 2. 定位 Python 脚本目录
    let scripts_dir = find_scripts_dir()
        .context("找不到 scripts/ 目录，请将 parse_favorites.py / generate_report.py 放到可执行文件同目录的 scripts/ 下")?;

    // 3. 准备输出目录（展开 ~）
    let out_dir = expand_tilde(&output);
    std::fs::create_dir_all(&out_dir)
        .with_context(|| format!("创建输出目录失败: {}", out_dir.display()))?;

    let data_json = out_dir.join("data.json");
    let report_html = out_dir.join("report.html");

    // 4. 解析收藏数据
    println!("正在解析收藏数据: {}", db_path);
    let status = Command::new("python3")
        .args([
            scripts_dir.join("parse_favorites.py").to_str().unwrap(),
            "--input",  &db_path,
            "--output", data_json.to_str().unwrap(),
        ])
        .status()
        .context("启动 python3 失败，请确认已安装 Python 3")?;
    if !status.success() {
        bail!("parse_favorites.py 执行失败（exit code: {}）", status);
    }

    // 5. 生成 HTML 报告
    println!("正在生成可视化报告...");
    let status = Command::new("python3")
        .args([
            scripts_dir.join("generate_report.py").to_str().unwrap(),
            "--input",  data_json.to_str().unwrap(),
            "--output", report_html.to_str().unwrap(),
            "--title",  &title,
        ])
        .status()
        .context("启动 python3 失败")?;
    if !status.success() {
        bail!("generate_report.py 执行失败（exit code: {}）", status);
    }

    println!("报告已生成: {}", report_html.display());
    println!("预览命令: open \"{}\"", report_html.display());

    if open {
        let _ = Command::new("open").arg(&report_html).status();
    }

    Ok(())
}

/// 查找 scripts/ 目录：可执行文件同目录 → 当前工作目录 → $WX_SCRIPTS_DIR
fn find_scripts_dir() -> Option<PathBuf> {
    // 环境变量优先
    if let Ok(dir) = std::env::var("WX_SCRIPTS_DIR") {
        let p = PathBuf::from(dir);
        if p.join("parse_favorites.py").exists() {
            return Some(p);
        }
    }
    // 可执行文件同目录
    if let Ok(exe) = std::env::current_exe() {
        let p = exe.parent()?.join("scripts");
        if p.join("parse_favorites.py").exists() {
            return Some(p);
        }
    }
    // 当前工作目录
    if let Ok(cwd) = std::env::current_dir() {
        let p = cwd.join("scripts");
        if p.join("parse_favorites.py").exists() {
            return Some(p);
        }
    }
    None
}

fn expand_tilde(path: &str) -> PathBuf {
    if path.starts_with("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(&path[2..]);
        }
    }
    PathBuf::from(path)
}
