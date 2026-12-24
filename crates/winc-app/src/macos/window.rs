//! 窗口外观与系统偏好的读取。
//!
//! - 红绿灯按钮在顶栏中垂直居中；顶栏中的标签可以拖动；双击顶栏的行为跟随系统偏好。
//! - 读取「减弱动态效果」、首选语言和系统版本；查询鼠标此刻在窗口中的位置（拖文件进来时用）。
//! - 测量时窗口静默（透明、点击穿透、不抢占焦点）。

use super::files::{ns_string, rust_string};
use super::*;
use objc2::Encode;
use objc2::runtime::Bool;

/// `NSWindowButton` 的前三个值：关闭、最小化、缩放。
pub(super) const BUTTONS: [usize; 3] = [0, 1, 2];

/// 返回鼠标此刻在窗口内容区中的位置（`AppKit` 的点，原点在左上角）；取不到时返回 `None`。
///
/// 从系统文件管理器拖文件进来时，系统不发鼠标移动事件，松手后的 `DroppedFile` 也不带位置；
/// 该事件在松手后立即处理，此时鼠标的位置就是落点。
pub fn mouse_location(window: &Window) -> Option<(f32, f32)> {
    let ns_window = ns_window(window)?;

    // SAFETY: `ns_window` 来自仍然存活的 winit 窗口，调用方在主线程调用。两个都是 NSWindow /
    // NSView 的公开只读方法，返回值是值类型的点和矩形；内容视图先判空再使用。
    unsafe {
        let point: CGPoint = msg_send![ns_window, mouseLocationOutsideOfEventStream];
        let content: *mut AnyObject = msg_send![ns_window, contentView];
        let bounds: CGRect = msg_send![content.as_ref()?, bounds];
        // 窗口坐标的原点在左下角；内容视图铺满整个窗口（标题栏透明），高度相同。
        Some((point.x as f32, (bounds.size.height - point.y) as f32))
    }
}

/// 是否为光标所在位置最上层的窗口；按住鼠标按键期间、取不到窗口时为是。
///
/// 鼠标移动事件不保证只发给光标下最上层的窗口：窗口在被其他窗口遮挡的位置仍可能收到。
/// 按住按键拖动时光标可以移到其他窗口上方，移动事件仍属于按下时的窗口。
pub fn under_cursor(window: &Window) -> bool {
    if ns_window(window).is_none() {
        return true;
    }
    // SAFETY: 调用方在主线程调用；`pressedMouseButtons` 是公开的类方法，返回整数。
    let pressed: usize = unsafe { msg_send![class!(NSEvent), pressedMouseButtons] };
    pressed != 0 || topmost_at_cursor(window)
}

/// 是否为光标所在位置最上层的窗口（不论是否按着鼠标按键）；取不到窗口时为否。
///
/// 范围包括其他应用的窗口：被其他应用的窗口挡住时为否。
pub fn topmost_at_cursor(window: &Window) -> bool {
    let Some(ns_window) = ns_window(window) else {
        return false;
    };
    // SAFETY: `ns_window` 来自仍然存活的 winit 窗口，调用方在主线程调用。`mouseLocation` 和
    // `windowNumberAtPoint:belowWindowWithWindowNumber:` 是公开的类方法，`windowNumber` 是公开的
    // 只读属性；参数和返回值都是整数或值类型的点，不涉及指针所有权。
    unsafe {
        let point: CGPoint = msg_send![class!(NSEvent), mouseLocation];
        // 第二个参数为 0 时从最上层的窗口开始查找，范围包括其他应用的窗口。
        let top: isize = msg_send![
            class!(NSWindow),
            windowNumberAtPoint: point,
            belowWindowWithWindowNumber: 0isize
        ];
        let own: isize = msg_send![ns_window, windowNumber];
        top == own
    }
}

/// 把窗口设为全透明、不画阴影、鼠标点击穿透到下方的窗口，用于测量。
///
/// 窗口仍然上屏并呈现（隐藏的窗口收不到重画事件，无法测量首帧），只是不可见、不可点击。
pub fn make_invisible(window: &Window) {
    let Some(ns_window) = ns_window(window) else {
        return;
    };

    // SAFETY: `ns_window` 来自仍然存活的 winit 窗口，调用方在主线程调用；三个调用都是
    // NSWindow 的公开 setter，参数是 `f64` 或 `bool` 值类型，不涉及指针所有权。
    unsafe {
        let () = msg_send![ns_window, setAlphaValue: 0.0f64];
        let () = msg_send![ns_window, setHasShadow: false];
        let () = msg_send![ns_window, setIgnoresMouseEvents: true];
    }
}

/// 是否有提示框或面板（sheet）挂在窗口上。
///
/// 弹出 sheet 时窗口会失去键盘焦点，但用户并没有离开窗口。
pub fn has_sheet(window: &Window) -> bool {
    let Some(ns_window) = ns_window(window) else {
        return false;
    };

    // SAFETY: `ns_window` 来自仍然存活的 winit 窗口，调用方在主线程调用；`attachedSheet` 是
    // NSWindow 的公开 getter，返回可能为空的指针，只判空不解引用。
    unsafe {
        let sheet: *mut AnyObject = msg_send![ns_window, attachedSheet];
        !sheet.is_null()
    }
}

/// 把窗口显示到屏幕上但不使其成为键盘焦点窗口，用于测量。
///
/// `winit` 的 `set_visible(true)` 调用 `makeKeyAndOrderFront:`，会从当前前台应用处抢走键盘焦点。
pub fn show_without_focus(window: &Window) {
    let Some(ns_window) = ns_window(window) else {
        return;
    };

    // SAFETY: `ns_window` 来自仍然存活的 winit 窗口，指向有效的 NSWindow；本函数只在主线程
    // 调用，满足 AppKit 的线程要求。`orderFrontRegardless` 只调整窗口层级，不激活应用，不
    // 抢占键盘焦点，也不转移窗口的所有权。
    unsafe {
        let () = msg_send![ns_window, orderFrontRegardless];
    }
}

/// `NSWindowStyleMaskFullScreen`：窗口处于全屏（或正在进入全屏）时 `styleMask` 含这一位。
const STYLE_FULL_SCREEN: usize = 1 << 14;

/// `NSWindowStyleMaskFullSizeContentView`：内容视图延伸到透明标题栏下方时 `styleMask` 含这一位。
const STYLE_FULL_SIZE_CONTENT_VIEW: usize = 1 << 15;

/// 项目窗口共用的 `tabbingIdentifier`：只有带该标识的窗口才会被 `AppKit` 合并到同一标签组。
const PROJECT_TABBING_ID: &str = "com.deeix.winc.project";

/// `NSWindowTabbingModeAutomatic`：允许系统将同标识窗口合并为原生标签页。
const TABBING_MODE_AUTOMATIC: isize = 0;

/// `NSWindowTabbingModeDisallowed`：禁止窗口参与原生标签页合并（设置窗口、临时窗口）。
const TABBING_MODE_DISALLOWED: isize = 2;

/// `NSWindowTitleVisible`：显示系统标题栏标题。
const TITLE_VISIBLE: isize = 0;

/// `NSWindowTitleHidden`：隐藏系统标题栏标题（单窗口自定义顶栏模式）。
const TITLE_HIDDEN: isize = 1;

/// `NSWindowAbove`：将新标签窗口排在目标窗口之后（右侧）。
const WINDOW_ABOVE: isize = 1;

/// `NSWindowBelow`：将新标签窗口排在目标窗口之前（左侧）。
const WINDOW_BELOW: isize = -1;

/// 配置 `window` 的原生窗口标签能力。
///
/// `allow_tabs` 为 `true` 时设置 `tabbingIdentifier` 为项目组标识并开启
/// `NSWindowTabbingModeAutomatic`；为 `false` 时设为 `NSWindowTabbingModeDisallowed`，确保独立
/// 设置窗口与临时窗口不会被合并进项目标签组。
pub fn configure_window_tabbing(window: &Window, allow_tabs: bool) {
    let Some(ns_window) = ns_window(window) else {
        return;
    };
    if allow_tabs {
        let Some(tabbing_id) = ns_string(PROJECT_TABBING_ID) else {
            return;
        };
        // SAFETY: `ns_window` 来自主线程上仍然存活的 `winit` 窗口，`tabbing_id` 是有效的
        // `NSString`；`setTabbingIdentifier:` 与 `setTabbingMode:` 都是 `NSWindow` 的公开
        // setter，不涉及指针所有权转移。
        unsafe {
            let () = msg_send![ns_window, setTabbingIdentifier: &*tabbing_id];
            let () = msg_send![ns_window, setTabbingMode: TABBING_MODE_AUTOMATIC];
        }
    } else {
        // SAFETY: `ns_window` 来自主线程上仍然存活的 `winit` 窗口，`setTabbingMode:` 是公开
        // setter，参数为 `NSInteger` 值类型。
        unsafe {
            let () = msg_send![ns_window, setTabbingMode: TABBING_MODE_DISALLOWED];
        }
    }
}

/// 在窗口加入原生项目标签组之前，将其从透明自定义标题栏切回系统标题栏，保持外框 `frame` 不变。
///
/// 窗口处于全屏或已经关闭 `NSWindowStyleMaskFullSizeContentView` 时不做修改。
pub fn prepare_window_for_tab_bar(window: &Window) {
    let Some(ns_window) = ns_window(window) else {
        return;
    };
    // SAFETY: `ns_window` 来自主线程上仍然存活的 `winit` 窗口，满足
    // [`prepare_ns_window_for_tab_bar`] 的前提。
    unsafe {
        prepare_ns_window_for_tab_bar(ns_window);
    }
}

/// 将指定的 `NSWindow` 从全尺寸内容视图切回系统标题栏以承载原生标签栏，并保持外框 `CGRect` 不变。
///
/// # Safety
///
/// `ns_window` 必须是主线程上有效的 `NSWindow`。
unsafe fn prepare_ns_window_for_tab_bar(ns_window: &AnyObject) {
    // SAFETY: 由调用方保证 `ns_window` 是主线程上有效的 `NSWindow`；调用的均为 `NSWindow` 的
    // 公开方法，参数与返回值为整数、布尔值或值类型 `CGRect`。
    unsafe {
        let style: usize = msg_send![ns_window, styleMask];
        if style & STYLE_FULL_SCREEN != 0 || style & STYLE_FULL_SIZE_CONTENT_VIEW == 0 {
            return;
        }
        let frame: CGRect = msg_send![ns_window, frame];
        let () = msg_send![ns_window, setStyleMask: style & !STYLE_FULL_SIZE_CONTENT_VIEW];
        let () = msg_send![ns_window, setTitlebarAppearsTransparent: Bool::NO];
        let () = msg_send![ns_window, setTitleVisibility: TITLE_VISIBLE];
        let () = msg_send![ns_window, setFrame: frame, display: Bool::NO];
    }
}

/// 将项目窗口 `tab` 作为新的原生标签页并入 `parent` 所在的标签组。
///
/// 合并前先将两个窗口切换到系统标题栏模式并确保二者启用了相同的项目 `tabbingIdentifier`，
/// 再调用 `AppKit` 的 `addTabbedWindow:ordered:`：`before` 为 `true` 时使用 `NSWindowBelow`
/// 插到 `parent` 左侧，否则使用 `NSWindowAbove` 插到 `parent` 右侧。
pub fn add_project_tab(parent: &Window, tab: &Window, before: bool) {
    prepare_window_for_tab_bar(parent);
    prepare_window_for_tab_bar(tab);
    configure_window_tabbing(parent, true);
    configure_window_tabbing(tab, true);

    let (Some(ns_parent), Some(ns_tab)) = (ns_window(parent), ns_window(tab)) else {
        return;
    };
    if std::ptr::eq(ns_parent, ns_tab) {
        return;
    }

    let ordering = if before { WINDOW_BELOW } else { WINDOW_ABOVE };
    // SAFETY: `ns_parent` 和 `ns_tab` 来自主线程上仍然存活的两个不同 `winit` 窗口；
    // `addTabbedWindow:ordered:` 是 `NSWindow` 的公开方法，由 `AppKit` 按引用计数管理标签组。
    unsafe {
        let () = msg_send![ns_parent, addTabbedWindow: ns_tab, ordered: ordering];
    }
}

/// 根据 `window` 当前 `tabGroup` 的原生标签栏状态同步窗口标题栏样式，返回是否正显示项目标签栏。
///
/// 非全屏状态下，标签栏可见（或同组有 2 个及以上窗口）时关闭
/// `NSWindowStyleMaskFullSizeContentView` 并恢复不透明系统标题栏；回到单窗口无标签栏时恢复
/// 透明标题栏与自定义顶栏布局，切换时保持外框 `CGRect` 不变。
pub fn sync_project_tab_chrome(window: &Window) -> bool {
    let Some(ns_window) = ns_window(window) else {
        return false;
    };

    // SAFETY: `ns_window` 来自主线程上仍然存活的 `winit` 窗口；`styleMask`、`tabGroup`、
    // `isTabBarVisible`、`windows`、`count` 及标题栏样式 setter 均为 `AppKit` 公开 API，
    // 返回的对象指针均先判空再解引用。
    unsafe {
        let style: usize = msg_send![ns_window, styleMask];
        let tab_group: *mut AnyObject = msg_send![ns_window, tabGroup];
        let tab_bar = if let Some(group) = tab_group.as_ref() {
            let visible: Bool = msg_send![group, isTabBarVisible];
            let group_windows: *mut AnyObject = msg_send![group, windows];
            let count: usize = group_windows
                .as_ref()
                .map_or(0, |array| msg_send![array, count]);
            visible.as_bool() || (style & STYLE_FULL_SCREEN == 0 && count >= 2)
        } else {
            false
        };

        if style & STYLE_FULL_SCREEN == 0 {
            let has_full_size = style & STYLE_FULL_SIZE_CONTENT_VIEW != 0;
            if has_full_size != !tab_bar {
                let frame: CGRect = msg_send![ns_window, frame];
                let next_style = if tab_bar {
                    style & !STYLE_FULL_SIZE_CONTENT_VIEW
                } else {
                    style | STYLE_FULL_SIZE_CONTENT_VIEW
                };
                let () = msg_send![ns_window, setStyleMask: next_style];
                let () = msg_send![ns_window, setTitlebarAppearsTransparent: Bool::new(!tab_bar)];
                let () = msg_send![
                    ns_window,
                    setTitleVisibility: if tab_bar { TITLE_VISIBLE } else { TITLE_HIDDEN }
                ];
                let () = msg_send![ns_window, setFrame: frame, display: Bool::NO];
            }
        }

        tab_bar
    }
}

/// 将传入的全部项目窗口按调用方顺序合并为同一个 `AppKit` 原生标签组，并同步各窗口的标题栏外观。
///
/// 少于 2 个窗口时不做处理；合并时以当前焦点窗口（或第一个窗口）为锚点，依次把尚未同组的窗口
/// 通过 `addTabbedWindow:ordered:` 追加到标签栏末尾，并在合并后保持锚点窗口为当前选中标签页。
pub fn merge_all_project_windows(windows: &[&Window]) {
    if windows.len() < 2 {
        return;
    }

    for window in windows {
        configure_window_tabbing(window, true);
        prepare_window_for_tab_bar(window);
    }

    let mut fallback = None;
    let mut anchor = None;
    for window in windows {
        let Some(ns_win) = ns_window(window) else {
            continue;
        };
        if fallback.is_none() {
            fallback = Some(ns_win);
        }
        // SAFETY: `ns_win` 来自主线程上仍然存活的 `winit` 窗口，`isKeyWindow` 是公开只读属性。
        let is_key: Bool = unsafe { msg_send![ns_win, isKeyWindow] };
        if is_key.as_bool() {
            anchor = Some(ns_win);
            break;
        }
    }

    if let Some(anchor) = anchor.or(fallback) {
        for window in windows {
            let Some(other) = ns_window(window) else {
                continue;
            };
            if std::ptr::eq(anchor, other) {
                continue;
            }
            // SAFETY: `anchor` 与 `other` 来自主线程上仍然存活的两个不同 `winit` 窗口；
            // `tabGroup`、`windows`、`lastObject` 及 `addTabbedWindow:ordered:` 均为 `AppKit` /
            // `Foundation` 公开 API，所有对象指针先判空再使用。
            unsafe {
                let anchor_group: *mut AnyObject = msg_send![anchor, tabGroup];
                let other_group: *mut AnyObject = msg_send![other, tabGroup];
                if !anchor_group.is_null() && std::ptr::eq(anchor_group, other_group) {
                    continue;
                }
                let mut tail = anchor;
                if let Some(group) = anchor_group.as_ref() {
                    let members: *mut AnyObject = msg_send![group, windows];
                    if let Some(members) = members.as_ref() {
                        let last: *mut AnyObject = msg_send![members, lastObject];
                        if let Some(last) = last.as_ref() {
                            tail = last;
                        }
                    }
                }
                let () = msg_send![tail, addTabbedWindow: other, ordered: WINDOW_ABOVE];
            }
        }
        // SAFETY: `anchor` 来自主线程上仍然存活的 `winit` 窗口；`tabGroup` 与
        // `setSelectedWindow:` 均为 `AppKit` 公开 API，`tabGroup` 先判空再使用。
        unsafe {
            let anchor_group: *mut AnyObject = msg_send![anchor, tabGroup];
            if let Some(group) = anchor_group.as_ref() {
                let () = msg_send![group, setSelectedWindow: anchor];
            }
        }
    }

    for window in windows {
        let _ = sync_project_tab_chrome(window);
    }
}

/// 应用即将退出（`applicationShouldTerminate:` 返回 `NSTerminateNow`）前抓取的原生窗口标签组
/// 快照：每组按标签栏从左到右的顺序记录各 `NSWindow` 的原始指针地址。
///
/// `winit` 在 `applicationWillTerminate:` 中会先对所有窗口调用 `close` 再派发
/// `ApplicationHandler::exiting`，而 `[NSWindow close]` 会将窗口移出其 `NSWindowTabGroup`；
/// 提前快照可保证 `exiting` 阶段写回 `state.json` 时仍能准确映射回各项目路径（窗口关闭后
/// `NSView.window` 仍指向同一个 `NSWindow` 对象）。
static EXIT_TAB_GROUPS: Mutex<Option<Vec<Vec<usize>>>> = Mutex::new(None);

/// 是否已在退出前抓取了原生窗口标签组快照。
///
/// 快照一旦建立，说明 `AppKit` 已确认终止应用，期间因 `winit` 关闭窗口触发的
/// `WindowEvent::Destroyed` 不应再覆写运行期记录的 `tabGroups`。
pub fn exit_tab_groups_captured() -> bool {
    EXIT_TAB_GROUPS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some()
}

/// 在 `applicationShouldTerminate:` 返回 `NSTerminateNow` 之前，从当前存活的 `NSApplication`
/// 窗口中抓取全部原生标签页分组（按从左到右顺序记录 `NSWindow` 指针地址）。
///
/// 只能在主线程调用。
pub(super) fn capture_exit_tab_groups() {
    // SAFETY: 调用方保证在主线程调用；`sharedApplication`、`windows`、`count`、`objectAtIndex:`
    // 均为 `AppKit` / `Foundation` 公开只读 API，所有对象指针均先判空再解引用，且 `index < count`。
    let groups = unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let app_windows: *mut AnyObject = app
            .as_ref()
            .map_or(std::ptr::null_mut(), |app| msg_send![app, windows]);
        if let Some(app_windows) = app_windows.as_ref() {
            let count: usize = msg_send![app_windows, count];
            let mut live: Vec<&AnyObject> = Vec::with_capacity(count);
            for index in 0..count {
                let member: *mut AnyObject = msg_send![app_windows, objectAtIndex: index];
                if let Some(win) = member.as_ref() {
                    live.push(win);
                }
            }
            collect_tab_group_ptrs(&live)
        } else {
            Vec::new()
        }
    };
    *EXIT_TAB_GROUPS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(groups);
}

/// 从给定的 `NSWindow` 列表中读取当前 `AppKit` 原生标签分组，每组按标签栏从左到右的顺序返回
/// 成员 `NSWindow` 指针地址，通过 `tabGroup` 指针去重，仅保留含 2 个及以上窗口的分组。
///
/// # Safety
///
/// 调用方必须在主线程调用，且 `ns_windows` 中每一项都必须是仍然存活的有效 `NSWindow`。
unsafe fn collect_tab_group_ptrs(ns_windows: &[&AnyObject]) -> Vec<Vec<usize>> {
    use std::collections::HashSet;

    let mut seen_groups = HashSet::new();
    let mut groups = Vec::new();
    for &ns_win in ns_windows {
        // SAFETY: 由调用方保证 `ns_win` 是主线程上有效的 `NSWindow`；`tabGroup`、`windows`、
        // `count` 与 `objectAtIndex:` 均为 `AppKit` / `Foundation` 公开只读 API，所有对象指针
        // 先判空再使用，`index` 严格小于 `count`。
        unsafe {
            let tab_group: *mut AnyObject = msg_send![ns_win, tabGroup];
            let Some(group) = tab_group.as_ref() else {
                continue;
            };
            if !seen_groups.insert(tab_group as usize) {
                continue;
            }
            let members: *mut AnyObject = msg_send![group, windows];
            let Some(members) = members.as_ref() else {
                continue;
            };
            let count: usize = msg_send![members, count];
            let mut ptrs = Vec::with_capacity(count);
            for index in 0..count {
                let member: *mut AnyObject = msg_send![members, objectAtIndex: index];
                if !member.is_null() {
                    ptrs.push(member as usize);
                }
            }
            if ptrs.len() >= 2 {
                groups.push(ptrs);
            }
        }
    }
    groups
}

/// 将 `NSWindow` 指针地址分组映射为已知的 [`WindowKey`](crate::winc::WindowKey) 分组，保持原
/// 左右顺序并过滤未知、重复或剩余不足 2 个窗口的分组。
fn resolve_tab_group_ptrs(
    raw_groups: &[Vec<usize>],
    by_ptr: &std::collections::HashMap<usize, crate::winc::WindowKey>,
) -> Vec<Vec<crate::winc::WindowKey>> {
    use std::collections::HashSet;

    let mut seen_keys = HashSet::new();
    let mut out = Vec::new();
    for group in raw_groups {
        let mut keys = Vec::with_capacity(group.len());
        for ptr in group {
            if let Some(&key) = by_ptr.get(ptr)
                && !seen_keys.contains(&key)
                && !keys.contains(&key)
            {
                keys.push(key);
            }
        }
        if keys.len() >= 2 {
            seen_keys.extend(keys.iter().copied());
            out.push(keys);
        }
    }
    out
}

/// 读取当前 `AppKit` 原生窗口标签分组，返回每个标签组按标签页顺序排列的
/// [`WindowKey`](crate::winc::WindowKey) 列表。
///
/// 若应用已进入退出流程并提前抓取了分组快照，则优先按该快照映射，避免 `winit` 关闭窗口拆散
/// `NSWindowTabGroup` 后读到空分组；其余时刻实时查询 `AppKit`。仅返回包含 2 个及以上已知窗口的
/// 标签组。
pub fn window_tab_groups(
    windows: &[(crate::winc::WindowKey, &Window)],
) -> Vec<Vec<crate::winc::WindowKey>> {
    use std::collections::HashMap;

    let mut by_ptr = HashMap::with_capacity(windows.len());
    let mut ns_windows = Vec::with_capacity(windows.len());
    for &(key, window) in windows {
        if let Some(ns_win) = ns_window(window) {
            by_ptr.insert(std::ptr::from_ref(ns_win) as usize, key);
            ns_windows.push(ns_win);
        }
    }

    if let Some(snapshot) = EXIT_TAB_GROUPS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
    {
        return resolve_tab_group_ptrs(snapshot, &by_ptr);
    }

    // SAFETY: `ns_windows` 中的每一项均来自主线程上仍然存活的 `winit` 窗口。
    let raw_groups = unsafe { collect_tab_group_ptrs(&ns_windows) };
    resolve_tab_group_ptrs(&raw_groups, &by_ptr)
}

/// 窗口的红绿灯：窗口模式下放进顶栏并垂直居中，全屏时交还给 `AppKit`。
///
/// 全屏时 `AppKit` 在屏幕顶部显示的标题栏中绘制红绿灯，并按其默认位置排列：进入全屏的过渡开始时
/// 按钮恢复到原来的位置；退出全屏的过渡期间 `AppKit` 重新排布标题栏，此时摆放的位置不会保留，因此
/// 过渡开始时隐藏标题栏容器，结束后按窗口模式摆放并重新显示。上述处理在通知发出时同步完成：监听不
/// 指定队列，通知中心在主线程上直接调用回调。释放时注销监听。
pub struct TrafficLights {
    shared: std::rc::Rc<Lights>,
    tokens: Vec<Retained<AnyObject>>,
}

/// [`TrafficLights`] 与通知回调共用的状态。
struct Lights {
    /// 窗口的 `NSWindow`，由本结构持有一份引用。
    window: Retained<AnyObject>,
    /// 顶栏的高度（逻辑像素），红绿灯在其中垂直居中。
    bar_height: f64,
    /// 第一个按钮距窗口左边缘的距离（逻辑像素）。
    left: f64,
    /// 最后一个按钮的右边缘距窗口左边缘的距离（逻辑像素），全屏时为 0。
    end: std::cell::Cell<f32>,
    /// 界面缩放倍数：逻辑像素乘以该值得到 `AppKit` 的点，按钮本身的大小不随之变化。
    zoom: std::cell::Cell<f64>,
    /// 第一次摆放之前 `AppKit` 给出的位置：标题栏容器的矩形和三个按钮的原点；全屏时恢复。
    native: std::cell::Cell<Option<(CGRect, [CGPoint; 3])>>,
    /// 窗口是否处于全屏或正在进入全屏；在全屏过渡开始时更新，早于 winit 报告的状态。
    fullscreen: std::cell::Cell<bool>,
    /// 是否正在退出全屏：退出的过渡开始时为真，结束时为假。
    exiting: std::cell::Cell<bool>,
    /// 按钮位置改变后调用，由应用重新计算布局并重画。
    moved: Box<dyn Fn()>,
}

impl TrafficLights {
    /// 管理 `window` 的红绿灯：按钮放进高 `bar_height` 的顶栏并垂直居中，第一个按钮距窗口左
    /// 边缘 `left`（逻辑像素）；全屏过渡中按钮的位置改变后调用 `moved`。取不到 `NSWindow` 时
    /// 返回 `None`。
    pub fn new(
        window: &Window,
        bar_height: f64,
        left: f64,
        moved: impl Fn() + 'static,
    ) -> Option<TrafficLights> {
        let ns_window = ns_window(window)?;
        // SAFETY: `ns_window` 是主线程上仍然存活的 NSWindow；`retain` 增加一次引用计数，由
        // `Retained` 在释放时归还。`styleMask` 是 NSWindow 的公开属性。
        let (window, style) = unsafe {
            let retained = Retained::retain(std::ptr::from_ref(ns_window).cast_mut())?;
            let style: usize = msg_send![ns_window, styleMask];
            (retained, style)
        };
        let fullscreen = style & STYLE_FULL_SCREEN != 0;
        let custom_title_bar = style & STYLE_FULL_SIZE_CONTENT_VIEW != 0;
        let shared = std::rc::Rc::new(Lights {
            window,
            bar_height,
            left,
            end: std::cell::Cell::new(if fullscreen || !custom_title_bar {
                0.0
            } else {
                winc_theme::TRAFFIC_LIGHTS_END
            }),
            zoom: std::cell::Cell::new(1.0),
            native: std::cell::Cell::new(None),
            fullscreen: std::cell::Cell::new(fullscreen),
            exiting: std::cell::Cell::new(false),
            moved: Box::new(moved),
        });
        let mut tokens = Vec::new();
        for (name, step) in [
            ("NSWindowWillEnterFullScreenNotification", Step::WillEnter),
            ("NSWindowWillExitFullScreenNotification", Step::WillExit),
            ("NSWindowDidExitFullScreenNotification", Step::DidExit),
        ] {
            let name = ns_string(name)?;
            let lights = std::rc::Rc::clone(&shared);
            let block = RcBlock::new(move |_note: *mut AnyObject| lights.transition(step));
            // SAFETY: `shared.window` 是仍然存活的 NSWindow，`name` 是有效的 NSString。监听只接收
            // 该窗口的通知；`queue` 为空，`block` 在发出通知的线程（主线程）上同步执行，由通知
            // 中心复制并持有。返回的监听对象由本结构持有，释放时注销。
            let token: Option<Retained<AnyObject>> = unsafe {
                let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
                let queue: *mut AnyObject = std::ptr::null_mut();
                msg_send![
                    center,
                    addObserverForName: &*name,
                    object: &*shared.window,
                    queue: queue,
                    usingBlock: &*block
                ]
            };
            tokens.extend(token);
        }
        Some(TrafficLights { shared, tokens })
    }

    /// 按当前状态摆放红绿灯，记下最后一个按钮右边缘的位置（见 [`Self::end`]），返回该位置是否
    /// 有变化。取不到按钮时不改变记录，返回 `false`，见 [`Lights::place`]。
    pub fn place(&self) -> bool {
        self.shared
            .place()
            .is_some_and(|end| self.shared.set_end(end))
    }

    /// 最后一个按钮的右边缘距窗口左边缘的距离（逻辑像素），布局据此在红绿灯右侧留出空间。
    /// 全屏时为 0，摆放之前是默认值 [`winc_theme::TRAFFIC_LIGHTS_END`]。
    pub fn end(&self) -> f32 {
        self.shared.end.get()
    }

    /// 窗口是否处于窗口模式：不在全屏中，也不在进入或退出全屏的过渡中。
    pub fn windowed(&self) -> bool {
        !self.shared.fullscreen.get() && !self.shared.exiting.get()
    }

    /// 设置界面缩放倍数 `zoom`，之后的 [`Self::place`] 按缩放后的顶栏摆放。
    pub fn set_zoom(&self, zoom: f64) {
        self.shared.zoom.set(zoom);
    }
}

impl Drop for TrafficLights {
    fn drop(&mut self) {
        // SAFETY: `defaultCenter` 始终返回有效的通知中心；每个 `token` 都是
        // `addObserverForName:object:queue:usingBlock:` 返回并由本结构持有的监听对象，注销已失效
        // 的监听同样安全。本结构随窗口在主线程上释放。
        unsafe {
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            for token in &self.tokens {
                let () = msg_send![center, removeObserver: &**token];
            }
        }
    }
}

/// 全屏过渡中需要处理的时刻。
#[derive(Clone, Copy)]
enum Step {
    /// 开始进入全屏。
    WillEnter,
    /// 开始退出全屏。
    WillExit,
    /// 已退出全屏。
    DidExit,
}

impl Lights {
    /// 当前窗口是否启用了全尺寸内容视图（自定义顶栏模式）。
    ///
    /// 显示原生项目标签栏时 `STYLE_FULL_SIZE_CONTENT_VIEW` 被清除，系统接管标题栏与红绿灯，
    /// 此时不再移动、隐藏或覆写标题栏容器。
    fn full_size_content_view(&self) -> bool {
        let ns_window = &*self.window;
        // SAFETY: `ns_window` 是本结构持有的 `NSWindow`，只在主线程上使用；`styleMask` 是公开
        // 只读属性。
        let style: usize = unsafe { msg_send![ns_window, styleMask] };
        style & STYLE_FULL_SIZE_CONTENT_VIEW != 0
    }

    /// 处理全屏过渡中的一个时刻（见 [`TrafficLights`]），之后通知应用重新布局。
    fn transition(&self, step: Step) {
        let custom = self.full_size_content_view();
        let end = match step {
            Step::WillEnter => {
                self.fullscreen.set(true);
                self.exiting.set(false);
                if custom {
                    self.set_hidden(false);
                    self.restore();
                }
                Some(0.0)
            }
            Step::WillExit => {
                self.fullscreen.set(false);
                self.exiting.set(true);
                if custom {
                    self.set_hidden(true);
                    self.place()
                } else {
                    Some(0.0)
                }
            }
            Step::DidExit => {
                self.fullscreen.set(false);
                self.exiting.set(false);
                if custom {
                    let end = self.place();
                    self.set_hidden(false);
                    end
                } else {
                    Some(0.0)
                }
            }
        };
        if let Some(end) = end {
            self.set_end(end);
        }
        (self.moved)();
    }

    /// 记下红绿灯右端的位置 `end`（逻辑像素），返回是否有变化。
    fn set_end(&self, end: f64) -> bool {
        let end = end as f32;
        self.end.replace(end).to_bits() != end.to_bits()
    }

    /// 窗口模式下把红绿灯移入顶栏并垂直居中，返回最后一个按钮右边缘距窗口左边缘的距离（逻辑
    /// 像素）；按钮间距由系统决定（macOS 26 为 23，更早的版本为 20）。
    ///
    /// 全屏或启用原生项目标签栏时不移动按钮，返回 0：系统不在自定义顶栏内绘制红绿灯，布局按无
    /// 红绿灯处理，顶栏左侧不保留其位置。取不到按钮时返回 `None`，调用方保留现有布局。
    fn place(&self) -> Option<f64> {
        if self.fullscreen.get() || !self.full_size_content_view() {
            return Some(0.0);
        }
        let ns_window = &*self.window;
        // SAFETY: `ns_window` 是本结构持有的 NSWindow，只在主线程上使用。用到的都是 NSWindow /
        // NSView 的公开方法，返回值先判空再使用。
        unsafe {
            let buttons = BUTTONS.map(|kind| {
                let button: *mut AnyObject = msg_send![ns_window, standardWindowButton: kind];
                button.as_ref()
            });
            let [Some(close), Some(minimize), Some(maximize)] = buttons else {
                return None;
            };
            let container = titlebar_container(close)?;
            if self.native.get().is_none() {
                let origin = |button: &AnyObject| {
                    let frame: CGRect = msg_send![button, frame];
                    frame.origin
                };
                let frame: CGRect = msg_send![container, frame];
                let origins = [origin(close), origin(minimize), origin(maximize)];
                self.native.set(Some((frame, origins)));
            }

            // NSView 默认以左下角为原点：容器的底边放在窗口顶部向下 `bar_height` 处，使其占满
            // 顶栏。`AppKit` 可能忽略设置的高度，但按钮相对容器底边摆放，结果相同。
            let zoom = self.zoom.get();
            let (bar_height, left) = (self.bar_height * zoom, self.left * zoom);
            let window_frame: CGRect = msg_send![ns_window, frame];
            let mut frame: CGRect = msg_send![container, frame];
            frame.size.height = bar_height;
            frame.origin.y = window_frame.size.height - bar_height;
            let () = msg_send![container, setFrame: frame];

            let close_frame: CGRect = msg_send![close, frame];
            let minimize_frame: CGRect = msg_send![minimize, frame];
            let spacing = minimize_frame.origin.x - close_frame.origin.x;

            let mut end = left;
            for (i, button) in [close, minimize, maximize].into_iter().enumerate() {
                let size: CGRect = msg_send![button, frame];
                let origin = CGPoint::new(
                    left + i as f64 * spacing,
                    ((bar_height - size.size.height) / 2.0).round(),
                );
                let () = msg_send![button, setFrameOrigin: origin];
                end = origin.x + size.size.width;
            }
            Some(end / zoom)
        }
    }

    /// 隐藏或显示标题栏容器（连同其中的红绿灯）；取不到容器时不做处理。
    fn set_hidden(&self, hidden: bool) {
        let ns_window = &*self.window;
        // SAFETY: 同 [`Lights::place`]；`setHidden:` 是 NSView 的公开方法。
        unsafe {
            let close: *mut AnyObject = msg_send![ns_window, standardWindowButton: BUTTONS[0]];
            if let Some(container) = close.as_ref().and_then(|close| titlebar_container(close)) {
                let () = msg_send![container, setHidden: Bool::new(hidden)];
            }
        }
    }

    /// 将标题栏容器和三个按钮恢复到首次摆放之前 `AppKit` 给出的位置；尚未摆放时不做处理。
    fn restore(&self) {
        let Some((frame, origins)) = self.native.get() else {
            return;
        };
        let ns_window = &*self.window;
        // SAFETY: 同 [`Lights::place`]。
        unsafe {
            let buttons = BUTTONS.map(|kind| {
                let button: *mut AnyObject = msg_send![ns_window, standardWindowButton: kind];
                button.as_ref()
            });
            let [Some(close), Some(_), Some(_)] = buttons else {
                return;
            };
            if let Some(container) = titlebar_container(close) {
                let () = msg_send![container, setFrame: frame];
            }
            for (button, origin) in buttons.into_iter().flatten().zip(origins) {
                let () = msg_send![button, setFrameOrigin: origin];
            }
        }
    }
}

/// 让顶栏中的标签可以拖动。
///
/// 标题栏透明、内容铺到标题栏下方时，`AppKit` 仍把标题栏那一条当作拖动窗口的区域：在那里
/// 按下并拖动，系统直接移动窗口，应用收不到拖动事件。本函数让内容视图对
/// `mouseDownCanMoveWindow` 返回 `NO`，使按下时不移动窗口；顶栏空白处由应用自己调用
/// `drag_window` 拖动窗口。必须在窗口显示之前调用。
pub fn keep_title_bar_drags(window: &Window) {
    if let Some(view) = ns_view(window) {
        add_cannot_move_window(view.class());
    }
}

type CanMoveWindow = extern "C-unwind" fn(*mut AnyObject, Sel) -> Bool;

/// 实现 `- (BOOL)mouseDownCanMoveWindow`：固定返回 `NO`，窗口不随内容视图中的按下而移动。
extern "C-unwind" fn cannot_move_window(_this: *mut AnyObject, _cmd: Sel) -> Bool {
    Bool::NO
}

/// 返回值和参数的类型编码：BOOL、self、_cmd。
///
/// BOOL 在 Apple 芯片上是 `B`，在 Intel 上是 `c`。
fn can_move_window_types() -> CString {
    CString::new(format!("{}@:", Bool::ENCODING)).expect("类型编码里没有 NUL")
}

/// 给 `class` 添加返回 `NO` 的 `mouseDownCanMoveWindow` 方法，返回是否添加成功；类自身已有该
/// 方法时不做任何事并返回 `false`。
fn add_cannot_move_window(class: &AnyClass) -> bool {
    let types = can_move_window_types();
    // SAFETY: `CanMoveWindow` 的签名与 `can_move_window_types` 给出的编码一致：返回 BOOL，
    // 参数依次为 self（@）、_cmd（:）。两者同为 `extern "C-unwind"` 函数指针，大小相同。
    // 父类 `NSView` 的实现被该类覆盖，只影响该类的实例。
    unsafe {
        let imp = std::mem::transmute::<CanMoveWindow, Imp>(cannot_move_window);
        add_raw_method(class, sel!(mouseDownCanMoveWindow), imp, &types)
    }
}

/// 处理双击顶栏：按系统的「连按窗口标题栏」偏好缩放或最小化窗口，偏好为「无操作」时不处理。
///
/// 缩放、最小化在当前事件处理完毕后开始（`performSelector:withObject:afterDelay:`，延迟为 0）：若在
/// winit 的事件回调中同步调用 `zoom:`，`AppKit` 在这次调用内执行完整个缩放动画，winit 将其间所有窗
/// 口大小变化推迟到回调返回后派发，动画期间界面不重画。由运行循环开始动画时，每一帧的大小变化都同步
/// 派发，界面随窗口逐帧重新布局（见 `WindowEvent::Resized` 的处理）。
pub fn title_bar_double_click(window: &Window) {
    let action = match action_on_double_click().as_deref() {
        Some("Minimize") => sel!(miniaturize:),
        Some("None") => return,
        // 「缩放」「填充」和没有设置过都按缩放处理；`zoom:` 在缩放和还原之间切换。
        _ => sel!(zoom:),
    };
    let Some(ns_window) = ns_window(window) else {
        return;
    };
    // SAFETY: `ns_window` 是主线程上仍然存活的 NSWindow；`zoom:`、`miniaturize:` 是它的公开动作
    // 方法，参数 `sender` 可以为空。`performSelector:withObject:afterDelay:` 在当前线程的运行循环
    // 上安排调用，并在调用前持有 `ns_window`。
    unsafe {
        let sender: *mut AnyObject = std::ptr::null_mut();
        let () = msg_send![
            ns_window,
            performSelector: action,
            withObject: sender,
            afterDelay: 0.0f64
        ];
    }
}

/// 用户是否在系统的辅助功能设置中打开了「减弱动态效果」。
pub fn reduce_motion() -> bool {
    // SAFETY: `NSWorkspace` 的 `sharedWorkspace` 和该只读属性都是公开 API，返回值先判空后使用。
    unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        workspace
            .as_ref()
            .is_some_and(|w| msg_send![w, accessibilityDisplayShouldReduceMotion])
    }
}

/// 返回用户在系统中排第一的首选语言（如 `zh-Hans-CN`、`en-US`）；无法取得时返回 `None`。
///
/// 从图形界面启动的应用没有 `LANG` 环境变量，因此需要向系统查询。
pub fn preferred_language() -> Option<String> {
    // SAFETY: NSLocale 的 `preferredLanguages` 是公开的类方法，返回 NSArray<NSString>；返回的
    // 对象先判空再使用，非空时是有效的 NSString，交给 `rust_string` 立即拷贝。
    unsafe {
        let languages: *mut AnyObject = msg_send![class!(NSLocale), preferredLanguages];
        let first: *mut AnyObject = msg_send![languages.as_ref()?, firstObject];
        rust_string(first.as_ref()?)
    }
}

/// 将应用选择的界面语言同步到 `NSUserDefaults` 的 `AppleLanguages`，使系统的打开/保存面板、
/// 关于窗口、窗口菜单、服务菜单及 `Sparkle` 更新窗口随用户选择显示对应语言。
///
/// 仅在以 `.app` 应用包运行时生效（`CFBundleIdentifier` 存在），避免测试或直接运行二进制时修改偏好。
/// 必须在初始化 `NSApplication`（`EventLoop::build`）之前调用，以在本次进程生效。
pub fn sync_apple_languages(choice: &winc_i18n::LocaleChoice) {
    // SAFETY: `NSBundle`、`NSUserDefaults`、`NSArray`、`NSString` 均为 Foundation 公开 API，
    // 返回值先判空再使用，传入的对象在本块内有效并由 Foundation 按引用计数持有。
    unsafe {
        let bundle: *mut AnyObject = msg_send![class!(NSBundle), mainBundle];
        let Some(bundle) = bundle.as_ref() else {
            return;
        };
        let bundle_id: *mut AnyObject = msg_send![bundle, bundleIdentifier];
        if bundle_id.is_null() {
            return;
        }
        let defaults: *mut AnyObject = msg_send![class!(NSUserDefaults), standardUserDefaults];
        let Some(defaults) = defaults.as_ref() else {
            return;
        };
        let Some(key) = ns_string("AppleLanguages") else {
            return;
        };
        match choice {
            winc_i18n::LocaleChoice::Auto => {
                let () = msg_send![defaults, removeObjectForKey: &*key];
            }
            winc_i18n::LocaleChoice::Fixed(locale) => {
                let tag = match locale {
                    winc_i18n::Locale::EnUs => "en",
                    winc_i18n::Locale::ZhCn => "zh-Hans",
                };
                let Some(lang) = ns_string(tag) else {
                    return;
                };
                let array: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: &*lang];
                if !array.is_null() {
                    let () = msg_send![defaults, setObject: array, forKey: &*key];
                }
            }
            winc_i18n::LocaleChoice::Custom(tag) => {
                let Some(lang) = ns_string(tag) else {
                    return;
                };
                let array: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: &*lang];
                if !array.is_null() {
                    let () = msg_send![defaults, setObject: array, forKey: &*key];
                }
            }
        }
    }
}

/// 返回系统的版本和内部版本号，例如「15.1 (24B83)」；无法取得时返回 `None`。可以在任何线程调用。
pub fn os_version() -> Option<String> {
    let version = sysctl_string(c"kern.osproductversion")?;
    Some(match sysctl_string(c"kern.osversion") {
        Some(build) => format!("{version} ({build})"),
        None => version,
    })
}

/// 返回系统窗口四角的圆角半径（`AppKit` 的点，顺序为左上、右上、右下、左下）；无法读取时为 0。
///
/// macOS 27 起读取窗口边框视图（内容视图的父视图）的 `effectiveCornerRadii`。更早的系统没有
/// 公开的接口，读取 `NSWindow` 的私有方法 `_cornerRadius`；系统不提供该方法时返回 0。
pub fn window_corner_radii(window: &Window) -> [f32; 4] {
    let Some(ns_window) = ns_window(window) else {
        return [0.0; 4];
    };
    let radii =
        frame_corner_radii(ns_window).unwrap_or_else(|| [private_corner_radius(ns_window); 4]);
    radii.map(|radius| {
        if radius.is_finite() && radius > 0.0 {
            radius as f32
        } else {
            0.0
        }
    })
}

/// 返回窗口边框视图的 `effectiveCornerRadii`（顺序为左上、右上、右下、左下）；系统早于
/// macOS 27 或该视图没有圆角配置时为 `None`。
fn frame_corner_radii(ns_window: &AnyObject) -> Option<[f64; 4]> {
    // SAFETY: `ns_window` 来自主线程上仍然存活的 winit 窗口。`contentView`、`superview` 返回
    // 视图或空指针；`respondsToSelector:` 是 NSObject 的公开方法；确认响应后调用的
    // `effectiveCornerRadii` 返回 `NSViewCornerRadii` 或空指针，其四个属性均为 `CGFloat`。
    unsafe {
        let content: *mut AnyObject = msg_send![ns_window, contentView];
        if content.is_null() {
            return None;
        }
        let frame: *mut AnyObject = msg_send![content, superview];
        if frame.is_null() {
            return None;
        }
        let responds: bool = msg_send![frame, respondsToSelector: sel!(effectiveCornerRadii)];
        if !responds {
            return None;
        }
        let radii: *mut AnyObject = msg_send![frame, effectiveCornerRadii];
        if radii.is_null() {
            return None;
        }
        Some([
            msg_send![radii, topLeft],
            msg_send![radii, topRight],
            msg_send![radii, bottomRight],
            msg_send![radii, bottomLeft],
        ])
    }
}

/// 返回 `NSWindow` 的私有方法 `_cornerRadius` 的结果；系统不提供该方法时为 0。
fn private_corner_radius(ns_window: &AnyObject) -> f64 {
    // SAFETY: `ns_window` 来自主线程上仍然存活的 winit 窗口；`respondsToSelector:` 是 NSObject 的
    // 公开方法。确认响应后调用的 `_cornerRadius` 不带参数，返回 `CGFloat`（64 位上为 `f64`）。
    unsafe {
        let responds: bool = msg_send![ns_window, respondsToSelector: sel!(_cornerRadius)];
        if responds {
            msg_send![ns_window, _cornerRadius]
        } else {
            0.0
        }
    }
}

/// 读取字符串类型的内核参数 `name`；不存在或不是 UTF-8 时返回 `None`。
fn sysctl_string(name: &std::ffi::CStr) -> Option<String> {
    let mut size = 0;
    // SAFETY: `name` 以 NUL 结尾；输出缓冲区为空，只取回长度写入 `size`。
    let status = unsafe {
        let null = std::ptr::null_mut();
        libc::sysctlbyname(name.as_ptr(), null, &mut size, null, 0)
    };
    if status != 0 || size == 0 {
        return None;
    }
    let mut bytes = vec![0u8; size];
    // SAFETY: `bytes` 有 `size` 字节，与 `size` 描述同一个缓冲区；不写入参数。
    let status = unsafe {
        let out = bytes.as_mut_ptr().cast();
        libc::sysctlbyname(name.as_ptr(), out, &mut size, std::ptr::null_mut(), 0)
    };
    if status != 0 {
        return None;
    }
    // 返回的长度含结尾的 NUL。
    bytes.truncate(size);
    let text = std::ffi::CStr::from_bytes_until_nul(&bytes).ok()?;
    text.to_str()
        .ok()
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

/// 读取全局偏好 `AppleActionOnDoubleClick`，没有设置过时返回 `None`。
fn action_on_double_click() -> Option<String> {
    // SAFETY: NSUserDefaults 和 NSString 的类方法是线程安全的公开 API；传入的 C 字符串以 NUL 结尾；
    // 返回的对象先判空再使用；`value` 是有效的 NSString，交给 `rust_string` 立即拷贝。
    unsafe {
        let defaults: *mut AnyObject = msg_send![class!(NSUserDefaults), standardUserDefaults];
        let defaults = defaults.as_ref()?;
        let name = c"AppleActionOnDoubleClick".as_ptr();
        let key: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: name];
        let key = key.as_ref()?;
        let value: *mut AnyObject = msg_send![defaults, stringForKey: key];
        rust_string(value.as_ref()?)
    }
}

/// 从按钮向上查找标题栏容器（`NSTitlebarContainerView`），找不到时返回 `None`。
///
/// 不同系统版本中间相隔的层数不同，因此最多向上查找 4 层。
///
/// # Safety
///
/// `view` 必须是有效的 NSView，并且在主线程上调用。
unsafe fn titlebar_container(view: &AnyObject) -> Option<&AnyObject> {
    let mut current = view;

    for _ in 0..4 {
        // SAFETY: 由调用方保证 `current` 是主线程上有效的 NSView，`superview` 可能为空。
        let parent: *mut AnyObject = unsafe { msg_send![current, superview] };
        // SAFETY: 父视图指针非空时指向有效的 NSView；本函数运行期间视图层级不会被修改，因此
        // 返回的引用与 `view` 的借用期同样有效。
        current = unsafe { parent.as_ref()? };

        if current
            .class()
            .name()
            .to_bytes()
            .ends_with(b"TitlebarContainerView")
        {
            return Some(current);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::resolve_tab_group_ptrs;
    use crate::winc::Winc;

    #[test]
    fn resolve_tab_group_ptrs_preserves_order_filters_unknown_and_dedups() {
        let mut winc = Winc::new(None, None);
        let k1 = winc.reserve().0;
        let k2 = winc.reserve().0;
        let k3 = winc.reserve().0;
        let k4 = winc.reserve().0;

        let by_ptr = HashMap::from([(0x100, k1), (0x200, k2), (0x300, k3), (0x400, k4)]);
        let raw = vec![
            // 未知指针被过滤，重复指针被去重，剩余 2 个按原顺序保留。
            vec![0x999, 0x200, 0x200, 0x100],
            // 未知指针过滤后只剩 1 个，退化丢弃（且不抢占后续分组对 k3 的归属）。
            vec![0x300, 0x888],
            // 与第一组重复的 0x100 被跳过，剩余 [k3, k4] 保留。
            vec![0x100, 0x300, 0x400],
            // 全部未知或空分组被忽略。
            vec![],
            vec![0x777, 0x666],
        ];

        assert_eq!(
            resolve_tab_group_ptrs(&raw, &by_ptr),
            vec![vec![k2, k1], vec![k3, k4]]
        );
        assert!(resolve_tab_group_ptrs(&raw, &HashMap::new()).is_empty());
        assert!(resolve_tab_group_ptrs(&[], &by_ptr).is_empty());
    }
}
