//! The only place that writes to the registry: read a value exactly (type and bytes),
//! put one back, delete one value, delete a key with everything under it. Only the
//! quarantine calls it, always after copying what it is about to remove. It refuses
//! anything but `HKCU\...` and `HKLM\...` (or their long names) at least two levels deep,
//! whatever it is told; the one exception is the value `Path` of the user's `Environment`.

use purifex_domain::path_list::VALUE;
use windows::core::HSTRING;
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS, LPARAM,
    WIN32_ERROR, WPARAM,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE,
    KEY_WOW64_64KEY, REG_OPTION_NON_VOLATILE, REG_VALUE_TYPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
};

/// More than this in one value is not touched: it is not a cache entry of an app.
const MAX_VALUE_BYTES: u32 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegError {
    /// The key or the value is not there.
    NotFound,
    /// Windows refused: it needs an administrator (or the key is protected).
    Denied,
    /// Not a place this module may touch, or a value too big.
    Refused,
    /// Any other Windows error code.
    Other(u32),
}

impl RegError {
    pub fn message(self) -> String {
        match self {
            RegError::NotFound => purifex_domain::ports::ALREADY_GONE.into(),
            RegError::Denied => "requiere administrador".into(),
            RegError::Refused => "lugar o tamaño no permitido".into(),
            RegError::Other(code) => format!("error del registro {code}"),
        }
    }
}

fn status(code: WIN32_ERROR) -> Result<(), RegError> {
    match code {
        ERROR_SUCCESS => Ok(()),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Err(RegError::NotFound),
        ERROR_ACCESS_DENIED => Err(RegError::Denied),
        other => Err(RegError::Other(other.0)),
    }
}

/// A value as Windows stores it: its type code and its bytes, exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawValue {
    pub kind: u32,
    pub data: Vec<u8>,
}

#[cfg(test)]
impl RawValue {
    /// The bytes of a text in UTF-16, followed by `nul` terminators.
    pub(super) fn utf16_bytes(text: &str, nul: usize) -> Vec<u8> {
        let mut data: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        data.extend(std::iter::repeat_n(0, nul * 2));
        data
    }

    /// A `REG_SZ` value.
    pub(super) fn sz(text: &str) -> RawValue {
        RawValue {
            kind: 1,
            data: Self::utf16_bytes(text, 1),
        }
    }
}

/// `HKCU\Software\X` as the root handle and the path below it. `value` is the value that is
/// meant, if one is: the environment of the person is one level deep and only its `PATH`
/// is edited.
fn split<'a>(path: &'a str, value: Option<&str>) -> Result<(HKEY, &'a str), RegError> {
    let (hive, sub) = path.split_once('\\').ok_or(RegError::Refused)?;
    let root = match hive {
        // The long names are how an app's own entry and the registry editor write them.
        "HKCU" | "HKEY_CURRENT_USER" => HKEY_CURRENT_USER,
        "HKLM" | "HKEY_LOCAL_MACHINE" => HKEY_LOCAL_MACHINE,
        _ => return Err(RegError::Refused),
    };
    let parts: Vec<&str> = sub.split('\\').collect();
    let environment = root == HKEY_CURRENT_USER
        && sub.eq_ignore_ascii_case("Environment")
        && value.is_some_and(|name| name.eq_ignore_ascii_case(VALUE));
    if (parts.len() < 2 && !environment)
        || parts
            .iter()
            .any(|p| p.is_empty() || *p == "." || *p == "..")
    {
        return Err(RegError::Refused);
    }
    Ok((root, sub))
}

struct Open(HKEY);

impl Open {
    fn new(
        path: &str,
        value: &str,
        access: windows::Win32::System::Registry::REG_SAM_FLAGS,
    ) -> Result<Open, RegError> {
        let (root, sub) = split(path, Some(value))?;
        let mut handle = HKEY::default();
        // SAFETY: `handle` is a live local and `sub` outlives the call.
        let code = unsafe {
            RegOpenKeyExW(
                root,
                &HSTRING::from(sub),
                None,
                access | KEY_WOW64_64KEY,
                &mut handle,
            )
        };
        status(code).map(|()| Open(handle))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: closes the handle opened in `new` or in `create`.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

/// Reads a value with its type and bytes.
pub fn read_value_raw(key: &str, name: &str) -> Result<RawValue, RegError> {
    let open = Open::new(key, name, KEY_READ)?;
    let name = HSTRING::from(name);
    let mut kind = REG_VALUE_TYPE(0);
    let mut size = 0u32;
    // SAFETY: the first call asks only for the size.
    let code =
        unsafe { RegQueryValueExW(open.0, &name, None, Some(&mut kind), None, Some(&mut size)) };
    status(code)?;
    if size > MAX_VALUE_BYTES {
        return Err(RegError::Refused);
    }
    // An empty value has no bytes to read.
    let mut data = vec![0u8; size as usize];
    if size > 0 {
        // SAFETY: `data` is as long as `size` says.
        let code = unsafe {
            RegQueryValueExW(
                open.0,
                &name,
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut size),
            )
        };
        status(code)?;
        data.truncate(size as usize);
    }
    Ok(RawValue { kind: kind.0, data })
}

/// Writes a value, creating the key (and its parents) when it is not there, so a value
/// can be put back into a key that was removed with it.
pub fn set_value_raw(key: &str, name: &str, value: &RawValue) -> Result<(), RegError> {
    if value.data.len() as u32 > MAX_VALUE_BYTES {
        return Err(RegError::Refused);
    }
    let (root, sub) = split(key, Some(name))?;
    let mut handle = HKEY::default();
    // SAFETY: `handle` is a live local and `sub` outlives the call.
    let code = unsafe {
        RegCreateKeyExW(
            root,
            &HSTRING::from(sub),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_WOW64_64KEY,
            None,
            &mut handle,
            None,
        )
    };
    status(code)?;
    let open = Open(handle);
    // SAFETY: `open.0` is a live handle and the data is as long as it says.
    let code = unsafe {
        RegSetValueExW(
            open.0,
            &HSTRING::from(name),
            None,
            REG_VALUE_TYPE(value.kind),
            Some(&value.data),
        )
    };
    status(code)
}

/// Deletes one value of a key. The key and its other values stay.
pub fn delete_value(key: &str, name: &str) -> Result<(), RegError> {
    let open = Open::new(key, name, KEY_SET_VALUE)?;
    // SAFETY: `open.0` is a live handle.
    let code = unsafe { RegDeleteValueW(open.0, &HSTRING::from(name)) };
    status(code)
}

/// Tells the open programs that the environment changed, so what they start sees it.
pub fn announce_environment() {
    let what = HSTRING::from("Environment");
    // SAFETY: `what` outlives the call, which waits for each window at most the time given.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(what.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            None,
        );
    }
}

/// Deletes a key with all its subkeys and values.
pub fn delete_key_tree(key: &str) -> Result<(), RegError> {
    let (root, sub) = split(key, None)?;
    // SAFETY: `root` is a predefined handle and `sub` outlives the call.
    let code = unsafe { RegDeleteTreeW(root, &HSTRING::from(sub)) };
    status(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key of the tests, removed when the test ends.
    struct Scratch(String);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let key = format!(r"HKCU\Software\PurifexTest\{name}_{}", std::process::id());
            let _ = delete_key_tree(&key);
            Scratch(key)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = delete_key_tree(&self.0);
        }
    }

    #[test]
    fn a_value_is_written_read_back_exactly_and_deleted_alone() {
        let k = Scratch::new("value");
        set_value_raw(&k.0, "a", &RawValue::sz("uno")).unwrap();
        set_value_raw(&k.0, "b", &RawValue::sz("dos")).unwrap();
        assert_eq!(read_value_raw(&k.0, "a").unwrap(), RawValue::sz("uno"));
        delete_value(&k.0, "a").unwrap();
        assert_eq!(read_value_raw(&k.0, "a"), Err(RegError::NotFound));
        assert_eq!(read_value_raw(&k.0, "b").unwrap(), RawValue::sz("dos"));
        assert_eq!(delete_value(&k.0, "a"), Err(RegError::NotFound));
    }

    #[test]
    fn a_key_goes_with_everything_under_it() {
        let k = Scratch::new("tree");
        set_value_raw(&format!(r"{}\hijo\nieto", k.0), "v", &RawValue::sz("x")).unwrap();
        delete_key_tree(&k.0).unwrap();
        assert_eq!(
            read_value_raw(&format!(r"{}\hijo\nieto", k.0), "v"),
            Err(RegError::NotFound)
        );
        assert_eq!(delete_key_tree(&k.0), Err(RegError::NotFound));
    }

    #[test]
    fn an_empty_value_and_a_binary_one_keep_their_type() {
        let k = Scratch::new("kinds");
        let empty = RawValue {
            kind: 3,
            data: vec![],
        };
        let binary = RawValue {
            kind: 3,
            data: vec![0, 1, 2, 255],
        };
        set_value_raw(&k.0, "empty", &empty).unwrap();
        set_value_raw(&k.0, "bin", &binary).unwrap();
        assert_eq!(read_value_raw(&k.0, "empty").unwrap(), empty);
        assert_eq!(read_value_raw(&k.0, "bin").unwrap(), binary);
    }

    #[test]
    fn broad_or_foreign_places_are_refused_before_touching_anything() {
        for key in [
            r"HKCU\Software",
            r"HKLM",
            r"HKCU",
            r"HKCR\Software\X",
            r"HKEY_CURRENT_USER\Software",
            r"HKEY_USERS\S-1\X",
            r"HKCU\Software\..\X",
            r"HKCU\Software\\X",
            r"C:\x\y",
        ] {
            assert_eq!(delete_key_tree(key), Err(RegError::Refused), "{key}");
            assert_eq!(delete_value(key, "v"), Err(RegError::Refused), "{key}");
            assert_eq!(read_value_raw(key, "v"), Err(RegError::Refused), "{key}");
            assert_eq!(
                set_value_raw(key, "v", &RawValue::sz("x")),
                Err(RegError::Refused),
                "{key}"
            );
        }
    }

    #[test]
    fn of_the_environment_of_the_person_only_the_path_is_reached() {
        let environment = r"HKCU\Environment";
        let other = "PurifexTestOtherValue";
        let text = RawValue::sz("x");
        assert_eq!(
            set_value_raw(environment, other, &text),
            Err(RegError::Refused)
        );
        assert_eq!(delete_value(environment, other), Err(RegError::Refused));
        assert_eq!(read_value_raw(environment, other), Err(RegError::Refused));
        assert_eq!(delete_key_tree(environment), Err(RegError::Refused));
        // The `PATH` of the machine is not this exception.
        assert_eq!(
            delete_value(r"HKLM\Environment", VALUE),
            Err(RegError::Refused)
        );
        // It is only looked at: the tests never write the real `PATH`.
        assert_ne!(read_value_raw(environment, VALUE), Err(RegError::Refused));
    }

    #[test]
    fn a_missing_key_is_not_found_and_a_protected_one_needs_an_administrator() {
        assert_eq!(
            read_value_raw(r"HKCU\Software\PurifexTest\no_existe_jamas", "v"),
            Err(RegError::NotFound)
        );
        // Without elevation Windows does not let a user write under HKLM\SOFTWARE.
        let denied = set_value_raw(r"HKLM\SOFTWARE\PurifexTestDenied", "v", &RawValue::sz("x"));
        if denied.is_ok() {
            let _ = delete_key_tree(r"HKLM\SOFTWARE\PurifexTestDenied");
        } else {
            assert_eq!(denied, Err(RegError::Denied));
        }
    }
}
