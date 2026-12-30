use crate::{json, Result, V};
use windows_sys::Win32::Security::Credentials::*;
const TARGET: &str = "Replique/OpenSubtitles/v1";
const PREVIOUS: &str = "Duoline/OpenSubtitles/v1";
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn fault() -> String {
    format!(
        "Windows Credential Manager error ({})",
        std::io::Error::last_os_error()
    )
}
fn read(target: &str) -> Result<Option<V>> {
    let mut p = std::ptr::null_mut();
    unsafe {
        if CredReadW(wide(target).as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 {
            if std::io::Error::last_os_error().raw_os_error() == Some(1168) {
                return Ok(None);
            }
            return Err(fault());
        }
        let c = &*p;
        let out = if c.CredentialBlob.is_null() {
            None
        } else {
            serde_json::from_slice(std::slice::from_raw_parts(
                c.CredentialBlob,
                c.CredentialBlobSize as usize,
            ))
            .ok()
        };
        CredFree(p.cast());
        out.map(Some)
            .ok_or("Saved credentials unreadable. Replace them in OpenSubtitles settings.".into())
    }
}
fn write(target: &str, v: &V) -> Result<()> {
    let mut name = wide(target);
    let mut label = wide("Réplique");
    let mut data = serde_json::to_vec(v).map_err(|_| "Cannot prepare account.")?;
    if data.len() > 2560 {
        return Err("Account details too long.".into());
    }
    unsafe {
        let mut item: CREDENTIALW = std::mem::zeroed();
        item.Type = CRED_TYPE_GENERIC;
        item.Persist = CRED_PERSIST_LOCAL_MACHINE;
        item.TargetName = name.as_mut_ptr();
        item.UserName = label.as_mut_ptr();
        item.CredentialBlob = data.as_mut_ptr();
        item.CredentialBlobSize = data.len() as u32;
        let ok = CredWriteW(&item, 0);
        data.fill(0);
        if ok == 0 {
            return Err(fault());
        }
    }
    Ok(())
}
fn delete(target: &str) -> Result<()> {
    if unsafe { CredDeleteW(wide(target).as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
        && std::io::Error::last_os_error().raw_os_error() != Some(1168)
    {
        return Err(fault());
    }
    Ok(())
}
// A restart between write and delete is safe. Never replace a different account.
fn migrate(previous: &str, target: &str) -> Result<()> {
    let Some(saved) = read(previous)? else {
        return Ok(());
    };
    if read(target)?.is_none() {
        write(target, &saved)?;
    }
    if read(target)?.as_ref() == Some(&saved) && read(previous)?.as_ref() == Some(&saved) {
        delete(previous)?;
    }
    Ok(())
}
pub fn upgrade() -> Result<()> {
    migrate(PREVIOUS, TARGET)
}
pub fn account() -> Result<V> {
    read(TARGET)?
        .ok_or("Save your OpenSubtitles account once to enable automatic downloads.".into())
}
pub fn manage(v: &V) -> Result<V> {
    match v["action"].as_str() {
        Some("forget") => {
            // A remaining old entry must not reappear after an explicit reset.
            delete(PREVIOUS)?;
            delete(TARGET)?;
        }
        Some("save") => {
            let mut a = read(TARGET)?.unwrap_or(json!({}));
            for k in ["api", "username", "password"] {
                if let Some(s) = v[k].as_str().filter(|s| !s.is_empty()) {
                    a[k] = json!(if k == "password" { s } else { s.trim() })
                }
            }
            if a["api"]
                .as_str()
                .is_none_or(|s| s.is_empty() || s.contains(['\n', '\r']))
            {
                return Err("Enter a valid OpenSubtitles API key.".into());
            }
            if a["username"].as_str().is_some_and(|s| !s.is_empty())
                != a["password"].as_str().is_some_and(|s| !s.is_empty())
            {
                return Err("Enter both your username and password, or leave both empty.".into());
            }
            if v["username"].as_str().is_some_and(|x| !x.is_empty())
                && v["password"].as_str().is_none_or(str::is_empty)
            {
                return Err("Re-enter the password when changing username.".into());
            }
            write(TARGET, &a)?;
        }
        _ => (),
    }
    let a = read(TARGET)?;
    Ok(json!({"saved":a.is_some(),"account":a.as_ref().is_some_and(|x|x["username"].is_string())}))
}
#[test]
fn windows_round_trip() {
    let name = format!("Replique/Test/{}", std::process::id());
    let secret = json!({"api":"dummy","username":"séance","password":"temporary"});
    write(&name, &secret).unwrap();
    let result = read(&name);
    delete(&name).unwrap();
    assert_eq!(result.unwrap(), Some(secret));
    assert!(read(&name).unwrap().is_none())
}
#[test]
fn upgrades_credentials_without_replacing_a_different_account() {
    let old = format!("Replique/Test/{}/source", std::process::id());
    let new = format!("Replique/Test/{}/destination", std::process::id());
    let a = json!({"api":"fixture","username":"séance","password":"temporary"});
    let b = json!({"api":"second fixture"});
    write(&old, &a).unwrap();
    write(&new, &b).unwrap();
    migrate(&old, &new).unwrap();
    assert!(read(&old).unwrap().as_ref() == Some(&a));
    assert!(read(&new).unwrap().as_ref() == Some(&b));
    delete(&new).unwrap();
    migrate(&old, &new).unwrap();
    assert!(read(&old).unwrap().is_none());
    assert!(read(&new).unwrap().as_ref() == Some(&a));
    write(&old, &a).unwrap();
    migrate(&old, &new).unwrap();
    migrate(&old, &new).unwrap();
    assert!(read(&old).unwrap().is_none());
    assert!(read(&new).unwrap().as_ref() == Some(&a));
    delete(&new).unwrap();
}
