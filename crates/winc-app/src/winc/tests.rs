//! `winc` 的测试辅助：测试中没有事件循环，直接加入窗口、执行处理完一个事件后的那一步（见
//! `app/snapshot/windows.rs`）。

use super::*;

impl Winc {
    /// 加入一个窗口，返回分到的编号（测试没有事件循环，用不到代理）。
    pub(crate) fn add_detached(&mut self, app: App) -> WindowKey {
        let (key, _) = self.reserve();
        self.add(key, app);
        key
    }

    /// 编号为 `key` 的窗口。
    ///
    /// # Panics
    ///
    /// 没有这个窗口时 panic。
    pub(crate) fn app(&mut self, key: WindowKey) -> &mut App {
        self.by_key(key).expect("没有这个窗口")
    }

    /// 测试用：按加入顺序返回所有窗口的编号。
    pub(crate) fn keys(&self) -> Vec<WindowKey> {
        self.windows.iter().map(|slot| slot.key).collect()
    }

    /// 测试用：把当前窗口设为 `key`，与窗口获得焦点时相同。
    pub(crate) fn set_active(&mut self, key: WindowKey) {
        self.activate(key);
    }

    /// 测试用：跑一遍处理完事件后的那一步，返回窗口的请求和是否该结束事件循环。
    pub(crate) fn settle_for_test(&mut self) -> (Vec<Request>, bool) {
        self.settle()
    }

    /// 测试用：记下其他窗口开着的目录。
    pub(crate) fn remember_windows_for_test(&mut self) {
        self.remember_windows();
    }

    /// 测试用：取出各语言服务器进程的事件并交给各窗口，与唤醒事件到达后相同。
    #[cfg(unix)]
    pub(crate) fn poll_lsp_for_test(&mut self) {
        self.shared.lsp.borrow_mut().drain(None);
        self.deliver_lsp();
    }

    /// 测试用：是否有语言服务器进程在运行或进行关闭握手。
    #[cfg(unix)]
    pub(crate) fn lsp_running_for_test(&self) -> bool {
        self.shared.lsp.borrow().running()
    }
}

fn test_root(name: &str) -> PathBuf {
    let temp = std::env::temp_dir();
    let dir = winc_config::files::canonicalize(&temp)
        .unwrap_or(temp)
        .join(format!("winc-restore-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn app_in_folder(folder: &Path) -> App {
    let mut editor = Editor::default();
    editor.open_folder(folder).unwrap();
    App::for_test(editor, winc_config::Config::default())
}

#[cfg(target_os = "macos")]
#[test]
fn restore_windows_single_tab_group_with_middle_active_tab() {
    let root = test_root("single-group");
    let (a, b, c, d, e) = (
        root.join("a"),
        root.join("b"),
        root.join("c"),
        root.join("d"),
        root.join("e"),
    );
    for dir in [&a, &b, &c, &d, &e] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut winc = Winc::new(None, None);
    let first = winc.add_detached(app_in_folder(&c));
    let leader = winc.app(first).session_key().unwrap();

    winc.restore_windows(
        &[a.clone(), b.clone(), d.clone(), e.clone()],
        &[vec![a.clone(), b.clone(), c, d.clone(), e.clone()]],
    );
    let (requests, _) = winc.settle_for_test();
    assert_eq!(
        requests,
        vec![
            Request::RestoreWindowInTab {
                folder: a,
                leader: leader.clone(),
                before: true,
            },
            Request::RestoreWindowInTab {
                folder: b,
                leader: leader.clone(),
                before: true,
            },
            Request::RestoreWindowInTab {
                folder: e,
                leader: leader.clone(),
                before: false,
            },
            Request::RestoreWindowInTab {
                folder: d,
                leader,
                before: false,
            },
            Request::Focus(first, None),
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "macos")]
#[test]
fn restore_windows_multiple_tab_groups_and_standalone() {
    let root = test_root("multi-group");
    let (a, b, c, d, e, f) = (
        root.join("a"),
        root.join("b"),
        root.join("c"),
        root.join("d"),
        root.join("e"),
        root.join("f"),
    );
    for dir in [&a, &b, &c, &d, &e, &f] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut winc = Winc::new(None, None);
    let first = winc.add_detached(app_in_folder(&a));
    let leader_a = winc.app(first).session_key().unwrap();

    winc.restore_windows(
        &[b.clone(), c.clone(), d.clone(), e.clone(), f.clone()],
        &[
            vec![c.clone(), d.clone(), e.clone()],
            vec![a.clone(), b.clone()],
        ],
    );
    let (requests, _) = winc.settle_for_test();
    assert_eq!(
        requests,
        vec![
            Request::RestoreWindowInTab {
                folder: b,
                leader: leader_a,
                before: false,
            },
            Request::RestoreWindow(c.clone()),
            Request::RestoreWindowInTab {
                folder: e,
                leader: c.clone(),
                before: false,
            },
            Request::RestoreWindowInTab {
                folder: d,
                leader: c,
                before: false,
            },
            Request::RestoreWindow(f),
            Request::Focus(first, None),
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "macos")]
#[test]
fn restore_windows_missing_folder_degrades_three_tab_group_to_two() {
    let root = test_root("degrade-3-to-2");
    let (a, b, missing) = (root.join("a"), root.join("b"), root.join("missing"));
    for dir in [&a, &b] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut winc = Winc::new(None, None);
    let first = winc.add_detached(app_in_folder(&a));
    let leader = winc.app(first).session_key().unwrap();

    winc.restore_windows(
        &[missing.clone(), b.clone()],
        &[vec![a.clone(), missing, b.clone()]],
    );
    let (requests, _) = winc.settle_for_test();
    assert_eq!(
        requests,
        vec![
            Request::RestoreWindowInTab {
                folder: b,
                leader,
                before: false,
            },
            Request::Focus(first, None),
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "macos")]
#[test]
fn restore_windows_missing_folder_degrades_two_tab_group_to_standalone() {
    let root = test_root("degrade-2-to-1");
    let (a, b, missing) = (root.join("a"), root.join("b"), root.join("missing"));
    for dir in [&a, &b] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut winc = Winc::new(None, None);
    let first = winc.add_detached(app_in_folder(&a));

    winc.restore_windows(&[b.clone(), missing.clone()], &[vec![b.clone(), missing]]);
    let (requests, _) = winc.settle_for_test();
    assert_eq!(
        requests,
        vec![Request::RestoreWindow(b), Request::Focus(first, None)]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "macos")]
#[test]
fn restore_windows_start_page_first_window_joins_surviving_tab_group() {
    let root = test_root("start-page-group");
    let (a, b, missing) = (root.join("a"), root.join("b"), root.join("missing"));
    for dir in [&a, &b] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut winc = Winc::new(None, None);
    let first = winc.add_detached(App::for_test(
        Editor::default(),
        winc_config::Config::default(),
    ));

    winc.restore_windows(
        &[a.clone(), b.clone()],
        &[vec![missing, a.clone(), b.clone()]],
    );
    let leader = winc.app(first).session_key().unwrap();
    let (requests, _) = winc.settle_for_test();
    assert_eq!(
        requests,
        vec![
            Request::RestoreWindowInTab {
                folder: b,
                leader,
                before: false,
            },
            Request::Focus(first, None),
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn restore_windows_ignores_tab_groups_on_non_macos() {
    let root = test_root("non-macos");
    let (a, b, c) = (root.join("a"), root.join("b"), root.join("c"));
    for dir in [&a, &b, &c] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut winc = Winc::new(None, None);
    let first = winc.add_detached(app_in_folder(&a));

    winc.restore_windows(
        &[b.clone(), c.clone()],
        &[vec![a.clone(), b.clone(), c.clone()]],
    );
    let (requests, _) = winc.settle_for_test();
    assert_eq!(
        requests,
        vec![
            Request::RestoreWindow(b),
            Request::RestoreWindow(c),
            Request::Focus(first, None),
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}
