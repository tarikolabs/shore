//! The Apps tab: the apps, websites, folders and documents the user picked, one tile
//! that opens those marked for work together, and the well-known
//! assistants for those who switch them on (#27). A tile only opens the page or starts
//! the app; PixelPerch itself sends them nothing.

pub mod panel;

use crate::config::{AiApp, AiCfg};
use crate::i18n::tr;
use crate::settings::edit::toml_string;
use crate::taskbar::pins::valid_app_id;
use crate::ui::brand::Brand;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

pub struct Link {
    /// How `ai.hidden` names it.
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    pub brand: Brand,
}

const fn link(id: &'static str, name: &'static str, brand: Brand, url: &'static str) -> Link {
    Link { id, name, url, brand }
}

pub const LINKS: [Link; 14] = [
    link("chatgpt", "ChatGPT", Brand::ChatGpt, "https://chatgpt.com/"),
    link("claude", "Claude", Brand::Claude, "https://claude.ai/"),
    link("gemini", "Gemini", Brand::Gemini, "https://gemini.google.com/"),
    link("perplexity", "Perplexity", Brand::Perplexity, "https://www.perplexity.ai/"),
    link("copilot", "Copilot", Brand::Copilot, "https://copilot.microsoft.com/"),
    link("grok", "Grok", Brand::Grok, "https://grok.com/"),
    link("deepseek", "DeepSeek", Brand::DeepSeek, "https://chat.deepseek.com/"),
    link("meta", "Meta AI", Brand::MetaAi, "https://www.meta.ai/"),
    link("mistral", "Mistral", Brand::Mistral, "https://chat.mistral.ai/"),
    link("qwen", "Qwen", Brand::Qwen, "https://chat.qwen.ai/"),
    link("kimi", "Kimi", Brand::Kimi, "https://www.kimi.com/"),
    link("notebooklm", "NotebookLM", Brand::NotebookLm, "https://notebooklm.google.com/"),
    link("poe", "Poe", Brand::Poe, "https://poe.com/"),
    link("huggingchat", "HuggingChat", Brand::HuggingFace, "https://huggingface.co/chat/"),
];

/// The most tiles the tab has room for: three rows of seven.
pub const MAX_TILES: usize = 21;

/// The longest name an added tile keeps.
const MAX_NAME: usize = 24;

/// What a tile shows above its name.
#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    Brand(Brand),
    /// The app's own icon, read from this.
    App(String),
    /// A website the user added.
    Site,
    Folder,
    /// "Start work": opens all that are marked for it.
    Work,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub name: String,
    pub target: String,
    pub face: Face,
}

/// The tiles the tab shows: "Start work" when something is marked for it, the built-in ones not hidden, then the
/// user's own that can be opened, as many as there is room for.
pub fn tiles(cfg: &AiCfg) -> Vec<Tile> {
    let built = LINKS
        .iter()
        .filter(|l| !is_hidden(cfg, l.id))
        .map(|l| Tile { name: l.name.into(), target: l.url.into(), face: Face::Brand(l.brand) });
    let own = cfg.apps.iter().filter(|a| opens(&a.target)).map(|a| Tile {
        name: a.name.chars().take(MAX_NAME).collect(),
        target: a.target.clone(),
        face: if is_site(&a.target) {
            Face::Site
        } else if is_folder(&a.target) {
            Face::Folder
        } else {
            Face::App(a.target.clone())
        },
    });
    let work = (!work(cfg).is_empty()).then(|| Tile { name: tr("Start work").into(), target: String::new(), face: Face::Work });
    work.into_iter().chain(built).chain(own).take(MAX_TILES).collect()
}

/// What "Start work" opens, in the tab's order.
pub fn work(cfg: &AiCfg) -> Vec<String> {
    cfg.apps.iter().filter(|a| a.work && opens(&a.target)).map(|a| a.target.clone()).collect()
}

/// Opens these one after the other. A folder on the network can take long to
/// answer, so all but websites wait on a thread of their own.
pub fn open_all(targets: Vec<String>) {
    let (sites, rest): (Vec<String>, Vec<String>) = targets.into_iter().filter(|t| opens(t)).partition(|t| is_site(t));
    crate::controls::system::let_come_forward();
    for s in &sites {
        crate::controls::system::open(s);
    }
    if rest.is_empty() {
        return;
    }
    let spawned = std::thread::Builder::new().name("apps-open".into()).spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let failed = rest.iter().filter(|t| !crate::taskbar::pins::invoke_item_and_wait(item_path(t))).count();
        if failed > 0 {
            crate::log::debug(&format!("apps: {failed} of {} did not open", rest.len()));
        }
    });
    if let Err(e) = spawned {
        crate::log::debug(&format!("apps: {e}"));
    }
}

/// A target as the shell takes it: a folder without its last `\`, but for a
/// whole drive's.
fn item_path(t: &str) -> &str {
    if is_folder(t) && t.len() > 3 { t.trim_end_matches('\\') } else { t }
}

pub fn is_hidden(cfg: &AiCfg, id: &str) -> bool {
    cfg.hidden.iter().any(|h| h == id)
}

/// Whether the tab has room for one more.
pub fn has_room(cfg: &AiCfg) -> bool {
    tiles(cfg).len() < MAX_TILES
}

pub fn is_site(target: &str) -> bool {
    let t = target.to_ascii_lowercase();
    (t.starts_with("https://") || t.starts_with("http://")) && site_host(target).is_some()
}

/// Whether `target` is something a tile may open: a web page, a Start app,
/// a program, a document or a folder. Told by its text alone, as the disk may
/// be slow. Anything else in the config is left out.
pub fn opens(target: &str) -> bool {
    if is_site(target) {
        return true;
    }
    if let Some(id) = target.strip_prefix(APPS_FOLDER) {
        return valid_app_id(id);
    }
    is_program_path(target) || is_document(target) || is_folder(target)
}

const APPS_FOLDER: &str = r"shell:AppsFolder\";

/// A full path (`C:\…`) to a program or a shortcut.
fn is_program_path(t: &str) -> bool {
    let lower = t.to_ascii_lowercase();
    on_drive(t) && t.len() > 3 && (lower.ends_with(".exe") || lower.ends_with(".lnk")) && !t.contains('"')
}

/// Files that are read, not run: a script would start at a click.
const DOCUMENTS: [&str; 21] = [
    "doc", "docx", "xls", "xlsx", "xlsm", "xlsb", "ppt", "pptx", "pdf", "txt", "csv", "rtf", "odt", "ods", "odp", "vsdx", "mpp", "msg", "png", "jpg", "jpeg",
];

pub fn is_document(t: &str) -> bool {
    let name = t.rsplit('\\').next().unwrap_or_default();
    is_full_path(t) && name.rsplit_once('.').is_some_and(|(_, e)| DOCUMENTS.iter().any(|d| e.eq_ignore_ascii_case(d)))
}

/// A folder is kept with a `\` at its end.
pub fn is_folder(t: &str) -> bool {
    is_full_path(t) && t.ends_with('\\')
}

fn on_drive(t: &str) -> bool {
    matches!(t.as_bytes(), [d, b':', b'\\', ..] if d.is_ascii_alphabetic())
}

/// `C:\…`, or `\\server\share…` as companies have them.
fn is_full_path(t: &str) -> bool {
    let shared = t.strip_prefix(r"\\").is_some_and(|rest| {
        let mut parts = rest.split('\\');
        let mut named = || parts.next().is_some_and(|p| !p.is_empty() && p != "?" && p != ".");
        named() && named()
    });
    (on_drive(t) || shared) && !t.contains(|c: char| c == '"' || c.is_control())
}

/// The host of an `http(s)://` link, when it looks like one.
fn site_host(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next()?.split(':').next()?;
    let ok = host.contains('.') && !host.starts_with('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    ok.then_some(host)
}

/// A site's name from its host: "chat.mistral.ai" is "Mistral".
fn site_name(host: &str) -> String {
    let labels: Vec<&str> = host.split('.').collect();
    let main = labels.len().checked_sub(2).map_or(labels[0], |i| labels[i]);
    let mut c = main.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// What "Paste link" adds: a web page's link, or the path of a program,
/// shortcut, document or folder that is there (Explorer's "Copy as path" puts
/// quotes around it).
pub fn from_paste(text: &str) -> Option<AiApp> {
    let t = text.trim().trim_matches('"').trim();
    if t.contains(['\r', '\n']) {
        return None;
    }
    if is_site(t) {
        return Some(AiApp { name: site_name(site_host(t)?), target: t.to_string(), work: false });
    }
    let path = std::path::Path::new(t);
    if is_full_path(t) && path.is_dir() {
        let bare = t.trim_end_matches('\\');
        let name = bare.rsplit('\\').next()?.chars().take(MAX_NAME).collect();
        return Some(AiApp { name, target: format!("{bare}\\"), work: false });
    }
    if !(is_program_path(t) || is_document(t)) || !path.is_file() {
        return None;
    }
    let name = path.file_stem()?.to_string_lossy().chars().take(MAX_NAME).collect();
    Some(AiApp { name, target: t.to_string(), work: false })
}

/// Start menu entries that take an app away rather than open one.
fn is_uninstaller(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("uninstall") || n.split_whitespace().any(|w| matches!(w, "kaldır" | "kaldir"))
}

/// The apps (name, AppUserModelID) Windows lists that
/// the tab doesn't have yet, by name.
pub fn found(apps: &[(String, String)], cfg: &AiCfg) -> Vec<AiApp> {
    let mut out: Vec<AiApp> = apps
        .iter()
        .filter(|(name, id)| !name.trim().is_empty() && !is_uninstaller(name) && valid_app_id(id))
        .map(|(name, id)| AiApp { name: name.chars().take(MAX_NAME).collect(), target: format!("{APPS_FOLDER}{id}"), work: false })
        .filter(|a| !cfg.apps.iter().any(|b| b.target.eq_ignore_ascii_case(&a.target)))
        .collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

/// `ai.apps` as a one-line TOML array of tables.
pub fn apps_toml(list: &[AiApp]) -> String {
    let items: Vec<String> = list.iter().map(|a| format!("{{ name = {}, target = {}{} }}", toml_string(&a.name), toml_string(&a.target), if a.work { ", work = true" } else { "" })).collect();
    format!("[{}]", items.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_assistants() -> AiCfg {
        AiCfg { hidden: vec![], apps: vec![] }
    }

    fn app(name: &str, target: &str) -> AiApp {
        AiApp { name: name.into(), target: target.into(), work: false }
    }

    #[test]
    fn switched_on_the_fourteen_assistants_show_in_order() {
        let t = tiles(&with_assistants());
        assert_eq!(t.len(), LINKS.len());
        assert_eq!(t[0].name, "ChatGPT");
        assert!(t.iter().all(|t| matches!(t.face, Face::Brand(_))));
    }

    #[test]
    fn at_first_the_tab_is_the_users_to_fill() {
        assert!(tiles(&AiCfg::default()).is_empty());
        let cfg = crate::config::parse("[ai]\napps = [{ name = \"Phind\", target = \"https://www.phind.com/\" }]").expect("parses");
        assert_eq!(tiles(&cfg.ai).iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Phind"]);
    }

    #[test]
    fn hidden_ones_go_and_added_ones_come_after_the_rest() {
        let cfg = AiCfg {
            hidden: vec!["poe".into(), "grok".into()],
            apps: vec![app("Claude", r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude"), app("Phind", "https://www.phind.com/")],
        };
        let t = tiles(&cfg);
        assert_eq!(t.len(), 14);
        assert!(!t.iter().any(|t| t.name == "Poe" || t.name == "Grok"));
        assert_eq!(t[12].face, Face::App(r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude".into()));
        assert_eq!(t[13].face, Face::Site);
    }

    #[test]
    fn targets_that_are_not_a_page_an_app_or_a_program_are_left_out() {
        for bad in ["javascript:alert(1)", "file:///C:/x.exe", "cmd /c del", r"C:\x.bat", "https://", "notepad.exe", r#"C:\a".exe"#] {
            assert!(!opens(bad), "{bad}");
        }
        for good in ["https://claude.ai/", "http://localhost.test:8080/x", r"shell:AppsFolder\Microsoft.Copilot_8wekyb3d8bbwe!App", r"C:\Apps\LM Studio\LM Studio.exe", r"D:\x\Jan.lnk"] {
            assert!(opens(good), "{good}");
        }
    }

    #[test]
    fn the_tab_never_has_more_tiles_than_it_has_room_for() {
        let cfg = AiCfg { hidden: vec![], apps: (0..20).map(|i| app(&format!("S{i}"), &format!("https://s{i}.example.com/"))).collect() };
        assert_eq!(tiles(&cfg).len(), MAX_TILES);
        assert!(!has_room(&cfg));
        assert!(has_room(&AiCfg::default()));
    }

    #[test]
    fn a_pasted_link_is_named_after_its_site() {
        assert_eq!(from_paste("  https://chat.mistral.ai/chat \n"), Some(app("Mistral", "https://chat.mistral.ai/chat")));
        assert_eq!(from_paste("https://www.phind.com").map(|a| a.name), Some("Phind".into()));
        assert_eq!(from_paste("https://claude.ai/new").map(|a| a.name), Some("Claude".into()));
        assert_eq!(from_paste("just some words"), None);
        assert_eq!(from_paste("javascript:alert(1)"), None);
        assert_eq!(from_paste("https://a.com/\nhttps://b.com/"), None);
    }

    #[test]
    fn a_pasted_program_path_is_kept_only_when_the_file_is_there() {
        let exe = std::env::current_exe().unwrap().to_string_lossy().to_string();
        let got = from_paste(&format!("\"{exe}\"")).expect("this test's own program");
        assert_eq!(got.target, exe);
        assert!(!got.name.is_empty());
        assert_eq!(from_paste(r"C:\nowhere\none.exe"), None);
    }

    #[test]
    fn folders_and_documents_open_but_scripts_do_not() {
        for good in [r"C:\Reports\", r"Z:\", r"\\server\share\", r"\\server\share\Ayşe\", r"C:\Reports\Bütçe 2026.XLSX", r"\\server\share\plan.pdf"] {
            assert!(opens(good), "{good}");
        }
        for bad in [r"C:\Reports", r"\\server\", r"\\?\C:\x\", r"\\.\pipe\x\", r"C:\x.ps1", r"C:\x.pdf.cmd", r"C:\x.vbs", r"reports\", r"\\server\share\x.js"] {
            assert!(!opens(bad), "{bad}");
        }
        assert_eq!(item_path(r"C:\Reports\"), r"C:\Reports");
        assert_eq!(item_path(r"Z:\"), r"Z:\");
        assert_eq!(item_path(r"C:\a.pdf"), r"C:\a.pdf");
    }

    #[test]
    fn a_pasted_folder_is_named_after_itself() {
        let dir = std::env::current_exe().unwrap().parent().unwrap().to_string_lossy().to_string();
        let last = dir.rsplit('\\').next().unwrap().chars().take(MAX_NAME).collect::<String>();
        for text in [format!("\"{dir}\""), format!("{dir}\\")] {
            let got = from_paste(&text).expect("the folder this test runs in");
            assert_eq!((got.name.as_str(), got.target), (last.as_str(), format!("{dir}\\")));
        }
        assert_eq!(from_paste(r"C:\nowhere\at all"), None);
    }

    #[test]
    fn words_in_any_language_can_be_pasted() {
        for text in ["caş", "aşk", "ş", "ğ:\\x", "c:ş"] {
            assert_eq!(from_paste(text), None, "{text}");
        }
    }

    #[test]
    fn start_work_comes_first_once_something_is_marked() {
        let mut cfg = AiCfg { hidden: LINKS.iter().map(|l| l.id.to_string()).collect(), apps: vec![app("Portal", "https://portal.example.com/"), app("Reports", r"C:\Reports\"), app("Bad", "cmd /c x")] };
        assert!(tiles(&cfg).iter().all(|t| t.face != Face::Work));
        for a in &mut cfg.apps {
            a.work = true;
        }
        let t = tiles(&cfg);
        assert_eq!(t.iter().map(|t| t.face.clone()).collect::<Vec<_>>(), [Face::Work, Face::Site, Face::Folder]);
        assert_eq!(work(&cfg), ["https://portal.example.com/", r"C:\Reports\"], "only what may be opened");
    }

    #[test]
    fn uninstallers_are_told_by_their_names() {
        for yes in ["Uninstall Zoom", "Git Uninstaller", "Zoom'u kaldır"] {
            assert!(is_uninstaller(yes), "{yes}");
        }
        for no in ["Microsoft Edge", "Excel", "Outlook"] {
            assert!(!is_uninstaller(no), "{no}");
        }
    }

    #[test]
    fn found_lists_the_apps_not_added_yet_once_each_by_name() {
        let apps = vec![
            ("Uninstall Zoom".to_string(), "Zoom.Uninstall".to_string()),
            ("Notepad".to_string(), "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App".to_string()),
            ("Claude".to_string(), "Claude_pzs8sxrjxfjjc!Claude".to_string()),
            ("ChatGPT".to_string(), "OpenAI.ChatGPT-Desktop_2p2nqsd0c76g0!ChatGPT".to_string()),
            ("ChatGPT".to_string(), "OpenAI.ChatGPT_other!App".to_string()),
        ];
        let cfg = AiCfg { hidden: vec![], apps: vec![app("Claude", r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude")] };
        let f = found(&apps, &cfg);
        assert_eq!(f.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["ChatGPT", "Notepad"]);
        assert!(f[0].target.starts_with(APPS_FOLDER));
    }

    #[test]
    fn added_ones_are_written_so_the_config_reads_them_back() {
        let list = vec![app("Say \"hi\"", r"C:\Apps\x.exe"), AiApp { name: "Reports".into(), target: r"C:\Reports\".into(), work: true }];
        let text = crate::settings::edit::set_value("", "ai", "apps", &apps_toml(&list));
        let cfg = crate::config::parse(&text).expect("parses");
        assert_eq!(cfg.ai.apps, list);
        assert_eq!(apps_toml(&[]), "[]");
    }
}
