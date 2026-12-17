//! 最近浏览与收藏的持久化：应用自己的 SQLite 数据库。
//!
//! 记录按 `(根目录绝对路径, 相对路径)` 保存，而不是按根目录标签：
//! 标签由根目录的顺序决定，删除或调换根目录后标签会变化，按标签保存会串到别的目录。
//! 页面仍使用「标签/相对路径」，由调用方（GUI）在读写时转换。
//!
//! 数据库位于用户数据目录（见 `config::app_data_dir`），更新应用或重装不会丢失。

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;

use crate::config::app_data_dir;

const DB_FILE_NAME: &str = "doc-reader.sqlite3";
/// 表结构版本：v1 按标签保存（已废弃，内容直接丢弃），v2 按根目录路径 + 相对路径保存
const SCHEMA_VERSION: i64 = 2;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS recent (
    root  TEXT NOT NULL,
    rel   TEXT NOT NULL,
    title TEXT NOT NULL,
    t     INTEGER NOT NULL,
    PRIMARY KEY (root, rel)
);
CREATE TABLE IF NOT EXISTS favorites (
    root  TEXT NOT NULL,
    rel   TEXT NOT NULL,
    title TEXT NOT NULL,
    t     INTEGER NOT NULL,
    PRIMARY KEY (root, rel)
);
";

const TABLES: [&str; 2] = ["recent", "favorites"];

/// 数据库默认位置
pub fn default_path() -> Result<PathBuf> {
    Ok(app_data_dir()?.join(DB_FILE_NAME))
}

/// 一条记录：所属根目录的绝对路径 + 根目录内的相对路径
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Row {
    pub root: String,
    pub rel: String,
    pub title: String,
    pub t: i64,
}

pub struct Store {
    conn: Connection,
}

/// 新记录的时间戳：取当前时间，但严格大于已有记录的最大值，保证排序稳定
fn next_stamp(conn: &Connection) -> rusqlite::Result<i64> {
    let max: Option<i64> = conn.query_row(
        "SELECT MAX(t) FROM (SELECT t FROM recent UNION ALL SELECT t FROM favorites)",
        [],
        |r| r.get(0),
    )?;
    let now = chrono::Utc::now().timestamp_millis();
    Ok(match max {
        Some(m) if m >= now => m + 1,
        _ => now,
    })
}

/// 删除 (root, rel) 本身及其子项的 SQL 条件（参数 ?1 = root，?2 = rel）
fn subtree_clause() -> &'static str {
    "root = ?1 AND (rel = ?2 OR substr(rel, 1, length(?2) + 1) = ?2 || '/')"
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)
                .with_context(|| format!("Failed to create data directory: {}", dir.display()))?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("Failed to open database: {}", path.display()))?;
        Self::init(conn)
    }

    #[cfg(test)]
    fn open_memory() -> Result<Store> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Store> {
        // WAL：写入中途异常退出时数据库仍可用；内存数据库会忽略该设置
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < SCHEMA_VERSION {
            // 旧结构不可迁移（按标签保存，无法可靠对应到根目录），直接重建
            conn.execute_batch("DROP TABLE IF EXISTS recent; DROP TABLE IF EXISTS favorites;")?;
            conn.execute_batch(SCHEMA)?;
            conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        Ok(Store { conn })
    }

    /// 最近浏览，最新的在前，最多 `max` 条
    pub fn recent(&self, max: usize) -> Result<Vec<Row>> {
        let mut stmt = self
            .conn
            .prepare("SELECT root, rel, title, t FROM recent ORDER BY t DESC LIMIT ?1")?;
        let rows = stmt.query_map(params![max as i64], row_from)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// 收藏，按加入时间排列（最早加入的在前）
    pub fn favorites(&self) -> Result<Vec<Row>> {
        let mut stmt = self
            .conn
            .prepare("SELECT root, rel, title, t FROM favorites ORDER BY t ASC")?;
        let rows = stmt.query_map([], row_from)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// 记录一次浏览：同一文件只保留一条，超出 `max` 时删除最早的记录
    pub fn add_recent(&mut self, root: &str, rel: &str, title: &str, max: usize) -> Result<()> {
        let tx = self.conn.transaction()?;
        let stamp = next_stamp(&tx)?;
        tx.execute(
            "INSERT OR REPLACE INTO recent (root, rel, title, t) VALUES (?1, ?2, ?3, ?4)",
            params![root, rel, title, stamp],
        )?;
        tx.execute(
            "DELETE FROM recent WHERE NOT EXISTS (
                 SELECT 1 FROM (SELECT root, rel FROM recent ORDER BY t DESC LIMIT ?1) k
                 WHERE k.root = recent.root AND k.rel = recent.rel)",
            params![max as i64],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// 加入或取消收藏
    pub fn set_favorite(&mut self, root: &str, rel: &str, title: &str, on: bool) -> Result<()> {
        if on {
            let stamp = next_stamp(&self.conn)?;
            self.conn.execute(
                "INSERT OR REPLACE INTO favorites (root, rel, title, t) VALUES (?1, ?2, ?3, ?4)",
                params![root, rel, title, stamp],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM favorites WHERE root = ?1 AND rel = ?2",
                params![root, rel],
            )?;
        }
        Ok(())
    }

    /// 更新标题（文档标题在内容读取后才能确定）
    pub fn set_title(&mut self, root: &str, rel: &str, title: &str) -> Result<()> {
        for table in TABLES {
            self.conn.execute(
                &format!("UPDATE {table} SET title = ?3 WHERE root = ?1 AND rel = ?2"),
                params![root, rel, title],
            )?;
        }
        Ok(())
    }

    /// 删除某个文件或目录（以及其下的子项）的记录
    pub fn drop_path(&mut self, root: &str, rel: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        for table in TABLES {
            tx.execute(
                &format!("DELETE FROM {table} WHERE {}", subtree_clause()),
                params![root, rel],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// 改名或移动：`old` 及其子项改为以 `new` 为前缀。
    /// 新位置上已有的记录会被替换（以被移动的记录为准）。
    pub fn remap_path(&mut self, old: (&str, &str), new: (&str, &str)) -> Result<()> {
        if old == new {
            return Ok(());
        }
        let (old_root, old_rel) = old;
        let (new_root, new_rel) = new;
        let tx = self.conn.transaction()?;
        for table in TABLES {
            // 1. 取出待移动的记录
            let moved: Vec<Row> = {
                let mut stmt = tx.prepare(&format!(
                    "SELECT root, rel, title, t FROM {table} WHERE {}",
                    subtree_clause()
                ))?;
                let rows = stmt.query_map(params![old_root, old_rel], row_from)?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };
            // 2. 删除旧记录，并删除新位置上的同名记录
            tx.execute(
                &format!("DELETE FROM {table} WHERE {}", subtree_clause()),
                params![old_root, old_rel],
            )?;
            tx.execute(
                &format!("DELETE FROM {table} WHERE {}", subtree_clause()),
                params![new_root, new_rel],
            )?;
            // 3. 以新路径写回（保留原来的标题与时间）
            for r in moved {
                let suffix = &r.rel[old_rel.len()..];
                let target_rel = format!("{new_rel}{suffix}");
                tx.execute(
                    &format!("INSERT OR REPLACE INTO {table} (root, rel, title, t) VALUES (?1, ?2, ?3, ?4)"),
                    params![new_root, target_rel, r.title, r.t],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// 删除不属于任何索引根目录的记录（根目录已在设置中移除或路径已变化）。
    /// `roots` 为当前所有根目录的绝对路径。返回删除的记录数。
    pub fn prune_roots(&mut self, roots: &[String]) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut removed = 0;
        for table in TABLES {
            let stored: Vec<String> = {
                let mut stmt = tx.prepare(&format!("SELECT DISTINCT root FROM {table}"))?;
                let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };
            for root in stored.into_iter().filter(|r| !roots.contains(r)) {
                removed += tx.execute(
                    &format!("DELETE FROM {table} WHERE root = ?1"),
                    params![root],
                )?;
            }
        }
        tx.commit()?;
        Ok(removed)
    }
}

fn row_from(r: &rusqlite::Row<'_>) -> rusqlite::Result<Row> {
    Ok(Row {
        root: r.get(0)?,
        rel: r.get(1)?,
        title: r.get(2)?,
        t: r.get(3)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rels(rows: &[Row]) -> Vec<String> {
        rows.iter().map(|r| r.rel.clone()).collect()
    }

    #[test]
    fn recent_is_deduplicated_and_capped() {
        let mut s = Store::open_memory().unwrap();
        s.add_recent("/r", "a.md", "a", 2).unwrap();
        s.add_recent("/r", "b.md", "b", 2).unwrap();
        s.add_recent("/r", "a.md", "a2", 2).unwrap();
        s.add_recent("/r", "c.md", "c", 2).unwrap();
        let r = s.recent(10).unwrap();
        assert_eq!(rels(&r), vec!["c.md", "a.md"], "超出上限时删除最早的记录");
        assert_eq!(r[1].title, "a2");
    }

    #[test]
    fn favorites_toggle_and_title_update() {
        let mut s = Store::open_memory().unwrap();
        s.set_favorite("/r", "a.md", "a", true).unwrap();
        s.set_favorite("/r", "b.md", "b", true).unwrap();
        s.set_title("/r", "a.md", "标题").unwrap();
        assert_eq!(rels(&s.favorites().unwrap()), vec!["a.md", "b.md"]);
        assert_eq!(s.favorites().unwrap()[0].title, "标题");
        s.set_favorite("/r", "a.md", "", false).unwrap();
        assert_eq!(rels(&s.favorites().unwrap()), vec!["b.md"]);
    }

    #[test]
    fn drop_matches_whole_segments_only() {
        let mut s = Store::open_memory().unwrap();
        s.set_favorite("/r", "A/x.md", "x", true).unwrap();
        s.set_favorite("/r", "A/sub/y.md", "y", true).unwrap();
        s.set_favorite("/r", "AB/z.md", "z", true).unwrap();
        s.add_recent("/r", "A/x.md", "x", 10).unwrap();
        s.drop_path("/r", "A").unwrap();
        assert_eq!(rels(&s.favorites().unwrap()), vec!["AB/z.md"]);
        assert!(s.recent(10).unwrap().is_empty());
    }

    #[test]
    fn remap_moves_subtree_across_roots_and_replaces_conflicts() {
        let mut s = Store::open_memory().unwrap();
        s.set_favorite("/r1", "A/x.md", "x", true).unwrap();
        s.set_favorite("/r1", "A/sub/y.md", "y", true).unwrap();
        s.set_favorite("/r2", "C/x.md", "old", true).unwrap(); // 目标位置上的旧记录
        s.set_favorite("/r1", "AB/z.md", "z", true).unwrap();
        s.add_recent("/r1", "A/sub/y.md", "y", 10).unwrap();
        // 移动到另一个根目录的 C 下
        s.remap_path(("/r1", "A"), ("/r2", "C")).unwrap();
        let favs = s.favorites().unwrap();
        assert_eq!(
            favs.iter()
                .map(|r| (r.root.as_str(), r.rel.as_str()))
                .collect::<Vec<_>>(),
            vec![("/r2", "C/x.md"), ("/r2", "C/sub/y.md"), ("/r1", "AB/z.md")]
        );
        assert_eq!(favs[0].title, "x", "冲突时以被移动的记录为准");
        assert_eq!(s.recent(10).unwrap()[0].rel, "C/sub/y.md");
    }

    #[test]
    fn prune_removes_records_of_unknown_root_paths() {
        let mut s = Store::open_memory().unwrap();
        s.set_favorite("/keep", "a.md", "a", true).unwrap();
        s.set_favorite("/gone", "b.md", "b", true).unwrap();
        s.add_recent("/gone", "c.md", "c", 10).unwrap();
        let removed = s.prune_roots(&["/keep".to_string()]).unwrap();
        assert_eq!(removed, 2);
        assert_eq!(rels(&s.favorites().unwrap()), vec!["a.md"]);
        assert!(s.recent(10).unwrap().is_empty());
    }

    #[test]
    fn old_schema_is_rebuilt() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE recent (path TEXT PRIMARY KEY, title TEXT, t INTEGER);")
            .unwrap();
        let s = Store::init(conn).unwrap();
        assert!(s.recent(10).unwrap().is_empty());
    }
}
