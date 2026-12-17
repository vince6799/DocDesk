use anyhow::Result;
use clap::Parser;

use docdesk::config::{self, Cli};
use docdesk::{index, log, watch_loop};

fn main() -> Result<()> {
    docdesk::install_panic_log();
    let cli = Cli::parse();
    let cfg = config::resolve(cli)?;
    if let Err(e) = docdesk::init_log(&cfg.log_dir) {
        eprintln!("Warning: {e:#} (logging to terminal only)");
    }
    docdesk::log_environment(&cfg);
    if !cfg.root_is_set() {
        anyhow::bail!("No index root set: use --root or set root in docdesk.toml");
    }

    for r in &cfg.roots {
        log(&format!("Root [{}]: {}", r.label, r.path.display()));
    }
    log(&format!("Theme: {}", cfg.theme.as_str()));

    // 首次启动：立即索引
    let last_fp = index(&cfg)?;
    if cfg.once {
        return Ok(());
    }
    watch_loop(&cfg, last_fp, || {});
    Ok(())
}
