//! The options of `purifex ui`: the window, or a picture of it, and where it starts.

use purifex_domain::view::Page;

/// A picture of the interface saved to a file instead of opening the window: how
/// the design is checked from a script.
#[derive(Debug, Clone, PartialEq)]
pub struct Screenshot {
    pub path: String,
    pub page: Page,
    /// In units (1/96 inch).
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct UiOptions {
    pub screenshot: Option<Screenshot>,
    /// Open on the apps page already looking for the traces of this app (how the program
    /// starts again as an administrator).
    pub find_traces: Option<String>,
    /// Open on the apps page going on with the uninstall of this app, by id (how the
    /// program starts again as an administrator to uninstall).
    pub uninstall: Option<String>,
    /// The same for the forced uninstall of the app of this id.
    pub force_uninstall: Option<String>,
    /// The same for applying the fix of this id.
    pub apply_fix: Option<String>,
    /// The same for undoing the change of this number.
    pub undo_fix: Option<u64>,
}

/// The options of `ui`, after the word.
pub fn parse<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<UiOptions, String> {
    let (mut path, mut page, mut size, mut scale) = (None, Page::Overview, (1440.0, 900.0), 1.0f32);
    let (mut find_traces, mut uninstall, mut force_uninstall) = (None, None, None);
    let (mut apply_fix, mut undo_fix) = (None, None);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| {
            args.next()
                .ok_or_else(|| format!("{name} necesita un valor"))
        };
        match arg {
            "--screenshot" => path = Some(value("--screenshot")?.to_string()),
            "--page" => page = parse_page(value("--page")?)?,
            "--size" => size = parse_size(value("--size")?)?,
            "--scale" => scale = parse_scale(value("--scale")?)?,
            "--find-traces" => find_traces = Some(value("--find-traces")?.to_string()),
            "--uninstall" => uninstall = Some(value("--uninstall")?.to_string()),
            "--force-uninstall" => {
                force_uninstall = Some(value("--force-uninstall")?.to_string());
            }
            "--apply-fix" => apply_fix = Some(value("--apply-fix")?.to_string()),
            "--undo-fix" => undo_fix = Some(parse_change(value("--undo-fix")?)?),
            other => return Err(format!("opción desconocida: {other}")),
        }
    }
    let screenshot = path.map(|path| Screenshot {
        path,
        page,
        width: size.0,
        height: size.1,
        scale,
    });
    Ok(UiOptions {
        screenshot,
        find_traces,
        uninstall,
        force_uninstall,
        apply_fix,
        undo_fix,
    })
}

/// The number of a change of the history.
fn parse_change(text: &str) -> Result<u64, String> {
    text.parse()
        .map_err(|_| format!("número de cambio no válido: {text}"))
}

/// The page named by `--page`.
fn parse_page(name: &str) -> Result<Page, String> {
    match name {
        "overview" => Ok(Page::Overview),
        "drivers" => Ok(Page::Drivers),
        "sessions" => Ok(Page::Sessions),
        "fixes" => Ok(Page::Fixes),
        "apps" => Ok(Page::Apps),
        "startup" => Ok(Page::Startup),
        "junk" => Ok(Page::Junk),
        "disk" => Ok(Page::Disk),
        other => Err(format!(
            "página desconocida: {other} (overview, drivers, sessions, fixes, apps, startup, junk, disk)"
        )),
    }
}

/// `--size ANCHOxALTO`, each between 400 and 4000 (300 and 4000 for the height).
fn parse_size(text: &str) -> Result<(f32, f32), String> {
    text.split_once('x')
        .and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))
        .filter(|(w, h)| (400.0..=4000.0).contains(w) && (300.0..=4000.0).contains(h))
        .ok_or_else(|| format!("--size: «{text}» no es ANCHOxALTO (por ejemplo 1440x900)"))
}

/// `--scale N`, between 0.5 and 4.
fn parse_scale(text: &str) -> Result<f32, String> {
    text.parse::<f32>()
        .ok()
        .filter(|s| (0.5..=4.0).contains(s))
        .ok_or_else(|| format!("--scale: «{text}» no es un número entre 0,5 y 4"))
}
