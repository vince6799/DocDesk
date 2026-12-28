use anyhow::Result;
use clap::Parser;
use docgrove::{log_info, log_warn};

use docgrove::config::{self, Cli};
use docgrove::{index, watch_loop};

fn main() -> Result<()> {
    docgrove::trace::init_tracing();
    docgrove::install_panic_log();
    let startup = docgrove::trace::flow("startup");
    let cli = Cli::parse();
    let cfg = config::resolve(cli)?;
    docgrove::apply_log_settings(cfg.log_level, cfg.log_timing);
    if let Err(e) = docgrove::init_log(&cfg.log_dir) {
        log_warn!("Warning: {e:#} (logging to terminal only)");
    }
    docgrove::log_environment(&cfg);
    if !cfg.root_is_set() {
        anyhow::bail!("No index root set: use --root or set root in docgrove.toml");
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
