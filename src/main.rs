use anyhow::Result;
use clap::Parser;
use docdesk::{log_info, log_warn};

use docdesk::config::{self, Cli};
use docdesk::{index, watch_loop};

fn main() -> Result<()> {
    docdesk::trace::init_tracing();
    docdesk::install_panic_log();
    let startup = docdesk::trace::flow("startup");
    let cli = Cli::parse();
    let cfg = config::resolve(cli)?;
    docdesk::apply_log_settings(cfg.log_level, cfg.log_timing);
    if let Err(e) = docdesk::init_log(&cfg.log_dir) {
        log_warn!("Warning: {e:#} (logging to terminal only)");
    }
    docdesk::log_environment(&cfg);
    if !cfg.root_is_set() {
        anyhow::bail!("No index root set: use --root or set root in docdesk.toml");
    }

    for r in &cfg.roots {
        log_info!("Root [{}]: {}", r.label, r.path.display());
    }
    log_info!("Theme: {}", cfg.theme.as_str());

    // 首次启动：立即索引
    let last_fp = index(&cfg)?;
    if cfg.once {
        return Ok(());
    }
    // 启动流程在进入监听循环前结束；每次定时检查各自开始流程
    drop(startup);
    watch_loop(&cfg, last_fp, || {});
    Ok(())
}
