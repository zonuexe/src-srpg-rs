//! `.eve` の `Open` / `Print` / `Read` / `Close` 等が使う仮想ファイルシステム。

use super::*;

/// 仮想ファイルシステムの状態。
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Vfs {
    /// キー = 正規化パス (小文字 / `/` 区切り)、値 = 行リスト。キャラメイキングの
    /// `Data\一時フォルダ\Pilot.txt` 書き出し等で使う。save/load を生き残る。
    #[serde(default)]
    virtual_files: std::collections::BTreeMap<String, Vec<String>>,
    /// 開いているファイルハンドル。スクリプト実行中のみ有効なので save/load では
    /// 持ち越さない。
    #[serde(skip)]
    open_files: std::collections::BTreeMap<String, OpenFileHandle>,
    #[serde(skip)]
    next_file_handle: u32,
}

/// 仮想ファイルシステムの開いているハンドル 1 件。
#[derive(Debug, Clone)]
struct OpenFileHandle {
    /// 正規化パス。
    path: String,
    /// 書き込みモード (`出力` / `追加`) なら `true`、読み込みモードなら `false`。
    write: bool,
    /// 読み込みカーソル (次に読む行 index)。
    read_cursor: usize,
    /// 直前の `Print` が改行しなかった (`Print F "…";`) なら `true`。次の `Print` は
    /// 最終行の続きに書く。
    line_open: bool,
}

impl App {
    /// パスを正規化する (`\` → `/`、小文字化、クォート / 前後空白除去)。
    pub(super) fn vfs_normalize(path: &str) -> String {
        path.trim()
            .trim_matches('"')
            .replace('\\', "/")
            .to_lowercase()
    }

    /// ファイルを開いてハンドル文字列を返す。
    /// `mode`: `入力`/`Input` = 読込、`出力`/`Output` = 書込 (切詰)、
    /// `追加`/`追加出力`/`Append` = 追記。
    pub fn vfs_open(&mut self, path: &str, mode: &str) -> String {
        let norm = Self::vfs_normalize(path);
        let m = mode.trim().trim_matches('"');
        let write = !matches!(m, "入力" | "Input" | "input");
        let append = matches!(m, "追加" | "追加出力" | "Append" | "append");
        if write && !append {
            self.vfs.virtual_files.insert(norm.clone(), Vec::new());
        } else {
            self.vfs.virtual_files.entry(norm.clone()).or_default();
        }
        let handle = format!("__fh{}", self.vfs.next_file_handle);
        self.vfs.next_file_handle = self.vfs.next_file_handle.wrapping_add(1);
        self.vfs.open_files.insert(
            handle.clone(),
            OpenFileHandle {
                path: norm,
                write,
                read_cursor: 0,
                line_open: false,
            },
        );
        handle
    }

    /// `s` が開いているファイルハンドルか。
    pub(crate) fn vfs_is_handle(&self, s: &str) -> bool {
        self.vfs.open_files.contains_key(s)
    }

    /// 開いているファイルに 1 行追記する。
    /// 開いているファイルへ書く (原典 `Print #f, msg` / `Print #f, msg;`)。`newline` が
    /// `false` なら改行せず、次の書き込みは同じ行の続きになる。
    pub fn vfs_print(&mut self, handle: &str, text: String, newline: bool) {
        let Some(h) = self.vfs.open_files.get_mut(handle) else {
            return;
        };
        let continue_line = h.line_open;
        h.line_open = !newline;
        let path = h.path.clone();
        let lines = self.vfs.virtual_files.entry(path).or_default();
        match lines.last_mut() {
            Some(last) if continue_line => last.push_str(&text),
            _ => lines.push(text),
        }
    }

    /// 開いているファイルから次の 1 行を読む。末尾 / 不正ハンドルなら `None`。
    pub fn vfs_read_line(&mut self, handle: &str) -> Option<String> {
        let (path, cursor) = {
            let h = self.vfs.open_files.get(handle)?;
            (h.path.clone(), h.read_cursor)
        };
        let line = self.vfs.virtual_files.get(&path)?.get(cursor).cloned();
        if line.is_some() {
            if let Some(h) = self.vfs.open_files.get_mut(handle) {
                h.read_cursor += 1;
            }
        }
        line
    }

    /// ファイルを閉じる。書き込みモードで閉じたファイルが pilot/unit 等の
    /// データファイルなら内容を再パースして GameDatabase に加法マージする
    /// (キャラメイキングが書き出したパイロットを使用可能にする)。
    pub fn vfs_close(&mut self, handle: &str) {
        let Some(h) = self.vfs.open_files.remove(handle) else {
            return;
        };
        if h.write {
            self.vfs_reload_data_file(&h.path);
        }
    }

    /// 仮想ファイルがデータファイル (`pilot.txt` 等) ならパースして DB に
    /// 加法マージする。パース失敗は黙って無視する。
    pub(super) fn vfs_reload_data_file(&mut self, path: &str) {
        let basename = path.rsplit('/').next().unwrap_or(path);
        let Some(lines) = self.vfs.virtual_files.get(path) else {
            return;
        };
        let text = lines.join("\n");
        // 書き戻されたデータは盤面へ加法マージする (取り込み規則はシナリオ読込と共通)。
        if matches!(
            basename,
            "pilot.txt" | "unit.txt" | "robot.txt" | "item.txt"
        ) {
            crate::scenario::ingest_data_file(self, basename, &text);
        }
    }

    /// 仮想ファイルの全行を返す (テスト / デバッグ用)。
    pub fn virtual_file_lines(&self, path: &str) -> Option<&[String]> {
        self.vfs
            .virtual_files
            .get(&Self::vfs_normalize(path))
            .map(Vec::as_slice)
    }

    /// 仮想ファイルが存在すれば basename を返す。`Dir(path, …)` 用。
    pub(crate) fn virtual_file_basename_if_exists(&self, path: &str) -> Option<String> {
        let norm = Self::vfs_normalize(path);
        if self.vfs.virtual_files.contains_key(&norm) {
            Some(norm.rsplit('/').next().unwrap_or(&norm).to_string())
        } else {
            None
        }
    }

    /// `FileExists(path)` — VFS に該当ファイルがあるなら true。
    pub(crate) fn virtual_file_exists(&self, path: &str) -> bool {
        let norm = Self::vfs_normalize(path);
        self.vfs.virtual_files.contains_key(&norm)
    }

    /// `FileLen(path)` — VFS 上のファイルサイズ (バイト数 = 行内 UTF-8 バイト
    /// + 改行 1 バイト/行)。未登録なら 0。
    pub(crate) fn virtual_file_len(&self, path: &str) -> u64 {
        let norm = Self::vfs_normalize(path);
        match self.vfs.virtual_files.get(&norm) {
            Some(lines) => lines.iter().map(|l| l.len() as u64 + 1).sum::<u64>(),
            None => 0,
        }
    }

    /// `Loc(handle)` — 開いているファイルの読み取りカーソル (行番号、0 起点)。
    /// 不正ハンドルなら 0。
    pub(crate) fn vfs_loc(&self, handle: &str) -> u64 {
        self.vfs
            .open_files
            .get(handle)
            .map(|h| h.read_cursor as u64)
            .unwrap_or(0)
    }

    /// `EOF(handle)` — 末尾 (= 読取可能な行が無い) なら true。
    pub(crate) fn vfs_eof(&self, handle: &str) -> bool {
        let Some(h) = self.vfs.open_files.get(handle) else {
            return true;
        };
        let Some(lines) = self.vfs.virtual_files.get(&h.path) else {
            return true;
        };
        h.read_cursor >= lines.len()
    }

    /// `LOF(handle)` — 開いているファイルの総行数。不正ハンドルなら 0。
    pub(crate) fn vfs_lof(&self, handle: &str) -> u64 {
        let Some(h) = self.vfs.open_files.get(handle) else {
            return 0;
        };
        self.vfs
            .virtual_files
            .get(&h.path)
            .map(|lines| lines.len() as u64)
            .unwrap_or(0)
    }

    /// `CreateFolder` — VFS に空フォルダエントリを作る。
    /// 実際の BTreeMap には `path/` キーで空 Vec を挿入する。
    pub(crate) fn vfs_ensure_folder(&mut self, norm_path: &str) {
        self.vfs
            .virtual_files
            .entry(norm_path.to_string())
            .or_default();
    }

    /// `RemoveFolder` — 指定パス以下のファイルを全削除する。
    pub(crate) fn vfs_remove_folder(&mut self, prefix: &str) {
        let prefix_slash = if prefix.ends_with('/') {
            prefix.to_string()
        } else {
            format!("{prefix}/")
        };
        self.vfs
            .virtual_files
            .retain(|k, _| !k.starts_with(&prefix_slash) && k != prefix);
    }

    /// `RemoveFile` — 仮想ファイルを削除する。
    pub(crate) fn vfs_remove_file(&mut self, path: &str) {
        let norm = Self::vfs_normalize(path);
        self.vfs.virtual_files.remove(&norm);
    }

    /// `RenameFile` — 仮想ファイルのパスを変更する。
    pub(crate) fn vfs_rename_file(&mut self, old_path: &str, new_path: &str) {
        let old_norm = Self::vfs_normalize(old_path);
        let new_norm = Self::vfs_normalize(new_path);
        if let Some(content) = self.vfs.virtual_files.remove(&old_norm) {
            self.vfs.virtual_files.insert(new_norm, content);
        }
    }

    /// `CopyFile` — 仮想ファイルをコピーする。
    pub(crate) fn vfs_copy_file(&mut self, src_path: &str, dst_path: &str) {
        let src_norm = Self::vfs_normalize(src_path);
        let dst_norm = Self::vfs_normalize(dst_path);
        if let Some(content) = self.vfs.virtual_files.get(&src_norm).cloned() {
            self.vfs.virtual_files.insert(dst_norm, content);
        }
    }
}
