use anyhow::Result;
use clap::Parser;

use docdesk::config::{self, Cli};
use docdesk::{index, log, watch_loop};

fn main() -> Result<()> {
    docdesk::install_panic_log();
    let cli = Cli::parse();
    let cfg = config::resolve(cli)?;
    if let Err(e) = docdesk::init_log(&cfg.log_dir) {
        eprintln!("警告: {e:#}（日志仅输出到终端）");
    }
    docdesk::log_environment(&cfg);
    if !cfg.root_is_set() {
        anyhow::bail!("未设置索引根目录：请使用 --root 或在 docdesk.toml 中设置 root");
    }

    for r in &cfg.roots {
        log(&format!("根目录 [{}]: {}", r.label, r.path.display()));
    }
    log(&format!("主题: {}", cfg.theme.as_str()));

    // 首次启动：立即索引
    let last_fp = index(&cfg)?;
    if cfg.once {
        return Ok(());
    }
    watch_loop(&cfg, last_fp, || {});
    Ok(())
}
