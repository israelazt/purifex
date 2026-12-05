//! The rules, as data: what each category is, what proves it and what removing it costs.
//! A new place is one line of `PLACES`; a new category, one arm of `text`.

use serde::{Deserialize, Serialize};

use super::{Class, Places, CACHEDIR_TAG, CARGO_TOML, PACKAGE_JSON};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategoryKind {
    RustBuild,
    NodeModules,
    NpmCache,
    PnpmStore,
    UvCache,
    GradleCache,
    CargoRegistry,
    VirtualMachines,
    AndroidEmulators,
    Games,
    Downloads,
    WindowsComponents,
    PurifexData,
}

/// What a category is called, whose it is, what it is and what removing it would mean.
type Text = (&'static str, Class, &'static str, &'static str);

const SHARED: &str = " Comparte archivos con otras carpetas (enlaces duros): quitarlo puede liberar menos de lo que se muestra.";

fn text(kind: CategoryKind) -> Text {
    use CategoryKind as K;
    use Class::{Regenerable, Unknown, Windows, Yours};
    match kind {
        K::RustBuild => ("Compilaciones de Rust", Regenerable, "Carpetas «target» con Cargo.toml al lado y CACHEDIR.TAG dentro.", "La próxima compilación empieza de cero y tarda más."),
        K::NodeModules => ("Carpetas node_modules", Regenerable, "Dependencias de proyectos de JavaScript, con su package.json al lado.", "Hay que instalarlas otra vez (con red) antes de usar cada proyecto. Si el proyecto no fija versiones, pueden cambiar."),
        K::NpmCache => ("Caché de npm", Regenerable, "Paquetes que npm guarda para no volver a descargarlos.", "npm los descarga otra vez cuando los necesite."),
        K::PnpmStore => ("Almacén y caché de pnpm", Regenerable, "Donde pnpm guarda los paquetes que usan los proyectos.", "pnpm los descarga otra vez. Mejor «pnpm store prune», que solo quita lo que nadie usa."),
        K::UvCache => ("Caché de uv", Regenerable, "Paquetes de Python que uv guarda para reutilizarlos.", "uv los descarga o compila otra vez."),
        K::GradleCache => ("Cachés de Gradle", Regenerable, "Dependencias y resultados que Gradle guarda.", "La siguiente compilación descarga y tarda más."),
        K::CargoRegistry => ("Registro de Cargo", Regenerable, "Código descargado de las dependencias de Rust.", "Cargo lo descarga otra vez al compilar."),
        K::VirtualMachines => ("Máquinas virtuales de VirtualBox", Yours, "Discos de máquinas virtuales, con todo lo que hay dentro de ellas.", "Se pierde la máquina y sus archivos. Solo tú sabes si las necesitas; se quitan desde VirtualBox."),
        K::AndroidEmulators => ("Emuladores de Android", Yours, "Dispositivos virtuales de Android y sus datos.", "Se pierden sus datos. Se quitan desde Android Studio."),
        K::Games => ("Juegos", Yours, "Carpetas donde Steam y Riot instalan juegos.", "Hay que descargarlos otra vez. Se quitan desde su lanzador."),
        K::Downloads => ("Descargas", Yours, "Tu carpeta de descargas.", "Puede no haber forma de recuperar un archivo: revísalos uno a uno."),
        K::WindowsComponents => ("Componentes de Windows (WinSxS)", Windows, "Piezas de Windows; parte son enlaces a archivos que se usan.", "No se borra a mano. Windows lo limpia con «Liberar espacio en disco»."),
        K::PurifexData => ("Datos de Purifex", Unknown, "Lo que guarda el propio Purifex: perfil de la ventana, cuarentena, análisis y registros.", "Aquí solo se muestra."),
    }
}

impl CategoryKind {
    pub const ALL: [Self; 13] = [
        Self::RustBuild,
        Self::NodeModules,
        Self::NpmCache,
        Self::PnpmStore,
        Self::UvCache,
        Self::GradleCache,
        Self::CargoRegistry,
        Self::VirtualMachines,
        Self::AndroidEmulators,
        Self::Games,
        Self::Downloads,
        Self::WindowsComponents,
        Self::PurifexData,
    ];

    pub fn label(self) -> &'static str {
        text(self).0
    }

    pub fn class(self) -> Class {
        text(self).1
    }

    pub fn what(self) -> &'static str {
        text(self).2
    }

    /// What removing it would mean.
    pub fn cost(self) -> String {
        let cost = text(self).3;
        if matches!(self, Self::NodeModules | Self::PnpmStore | Self::UvCache) {
            format!("{cost}{SHARED}")
        } else {
            cost.to_string()
        }
    }

    /// Whether its places are what it holds inside, and not the folder itself.
    pub(super) fn breaks_down(self) -> bool {
        self == Self::PurifexData
    }
}

/// What a known place hangs from.
#[derive(Clone, Copy)]
enum Base {
    Profile,
    Local,
    Windows,
    SystemRoot,
}

const PLACES: [(Base, &str, CategoryKind); 15] = [
    (Base::Local, "npm-cache", CategoryKind::NpmCache),
    // Not the whole of `pnpm`: global programs live next to its store.
    (Base::Local, r"pnpm\store", CategoryKind::PnpmStore),
    (Base::Local, "pnpm-cache", CategoryKind::PnpmStore),
    // Not the whole of `uv`: Pythons and tools live next to its cache.
    (Base::Local, r"uv\cache", CategoryKind::UvCache),
    (Base::Profile, r".gradle\caches", CategoryKind::GradleCache),
    (
        Base::Profile,
        r".cargo\registry",
        CategoryKind::CargoRegistry,
    ),
    (
        Base::Profile,
        "VirtualBox VMs",
        CategoryKind::VirtualMachines,
    ),
    (
        Base::Profile,
        r".android\avd",
        CategoryKind::AndroidEmulators,
    ),
    (Base::SystemRoot, "Riot Games", CategoryKind::Games),
    (
        Base::SystemRoot,
        r"Program Files (x86)\Steam\steamapps",
        CategoryKind::Games,
    ),
    (
        Base::SystemRoot,
        r"Program Files\Steam\steamapps",
        CategoryKind::Games,
    ),
    (Base::Profile, "Downloads", CategoryKind::Downloads),
    (Base::Windows, "WinSxS", CategoryKind::WindowsComponents),
    (Base::Local, "Purifex", CategoryKind::PurifexData),
    (Base::Local, r"Fexarium\Purifex", CategoryKind::PurifexData),
];

/// What a name proves, given the files inside the folder and the ones next to it.
pub(super) fn by_proof(name: &str, inside: u8, beside: u8) -> Option<CategoryKind> {
    let is = |wanted: &str| name.eq_ignore_ascii_case(wanted);
    if is("target") && inside & CACHEDIR_TAG != 0 && beside & CARGO_TOML != 0 {
        Some(CategoryKind::RustBuild)
    } else if is("node_modules") && beside & PACKAGE_JSON != 0 {
        Some(CategoryKind::NodeModules)
    } else {
        None
    }
}

/// The known places as a tree of names below the root of a walk, so each folder is matched
/// by its parent's step and its own name, without building its path.
pub(super) struct Known {
    steps: Vec<(usize, String, usize)>,
    kinds: Vec<Option<CategoryKind>>,
}

fn names(path: &str) -> impl Iterator<Item = String> + '_ {
    path.split('\\')
        .filter(|n| !n.is_empty())
        .map(str::to_lowercase)
}

/// Whether two names are the same folder; without allocating when they are plain ASCII.
fn same(step: &str, name: &str) -> bool {
    step.eq_ignore_ascii_case(name) || (!name.is_ascii() && step == name.to_lowercase())
}

impl Known {
    pub(super) const ROOT: usize = 0;

    pub(super) fn new(places: &Places, walk_root: &str) -> Self {
        let mut known = Self {
            steps: Vec::new(),
            kinds: vec![None],
        };
        let root: Vec<String> = names(walk_root).collect();
        for (base, rest, kind) in PLACES {
            let base = match base {
                Base::Profile => &places.profile,
                Base::Local => &places.local_app_data,
                Base::Windows => &places.windows,
                Base::SystemRoot => &places.system_root,
            };
            if base.is_empty() {
                continue;
            }
            let full: Vec<String> = names(base).chain(names(rest)).collect();
            if let Some(below) = full.strip_prefix(root.as_slice()) {
                known.add(below, kind);
            }
        }
        known
    }

    fn add(&mut self, below: &[String], kind: CategoryKind) {
        let mut at = Self::ROOT;
        for name in below {
            at = match self.child(at, name) {
                Some(next) => next,
                None => {
                    let next = self.kinds.len();
                    self.kinds.push(None);
                    self.steps.push((at, name.clone(), next));
                    next
                }
            };
        }
        self.kinds[at] = Some(kind);
    }

    pub(super) fn child(&self, node: usize, name: &str) -> Option<usize> {
        self.steps
            .iter()
            .find(|(from, step, _)| *from == node && same(step, name))
            .map(|(_, _, to)| *to)
    }

    pub(super) fn kind(&self, node: usize) -> Option<CategoryKind> {
        self.kinds.get(node).copied().flatten()
    }
}
