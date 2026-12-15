//! Example package. Each invocation gets its own instance, discarded after return.
#![crate_type = "cdylib"]

#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: u32) -> *mut u8 {
    let buf = vec![0u8; len as usize].into_boxed_slice();
    Box::into_raw(buf).cast()
}

fn output(bytes: &[u8]) -> u64 {
    ((bytes.as_ptr() as u64) << 32) | bytes.len() as u64
}

#[unsafe(no_mangle)]
pub extern "C" fn editor(_ptr: *const u8, _len: u32) -> u64 {
    output(br#"[{"label":"Example summary","field":"description","value":"Example from Stamp"}]"#)
}

/// # Safety
/// The host supplies the input buffer. Opt-in retry example on empty saves.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn after_commit(ptr: *const u8, len: u32) -> u64 {
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
    if std::str::from_utf8(bytes)
        .unwrap_or_default()
        .contains(r#""changes":{}"#)
    {
        return output(b"retry");
    }
    output(b"")
}

/// # Safety
/// The host supplies a readable field buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tv_validate(ptr: *const u8, len: u32) -> u64 {
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
    if bytes.is_empty() || bytes.starts_with(b"SKU-") {
        output(b"")
    } else {
        output(b"invalid")
    }
}

// Opt-in examples for packages that freeze edits, addresses or schedules.
// None of these vetoes are subscribed by the default Stamp manifest.
#[unsafe(no_mangle)]
pub extern "C" fn update(_ptr: *const u8, _len: u32) -> u64 {
    output(b"Updates frozen")
}
#[unsafe(no_mangle)]
pub extern "C" fn move_resource(_ptr: *const u8, _len: u32) -> u64 {
    output(b"Addresses frozen")
}
#[unsafe(no_mangle)]
pub extern "C" fn schedule(_ptr: *const u8, _len: u32) -> u64 {
    output(b"Schedules frozen")
}

#[unsafe(no_mangle)]
pub extern "C" fn resource(_ptr: *const u8, _len: u32) -> u64 {
    output(b"**Stamp document**")
}

#[unsafe(no_mangle)]
pub extern "C" fn snippet(_ptr: *const u8, _len: u32) -> u64 {
    output(b"Hello from Stamp")
}

/// # Safety
/// The host passes a readable input buffer returned by alloc.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storage(ptr: *const u8, len: u32) -> u64 {
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
    if std::str::from_utf8(bytes)
        .unwrap_or_default()
        .contains(r#""hook":"snippet""#)
    {
        output(br#"{"last":"snippet"}"#)
    } else {
        output(br#"{"last":"render"}"#)
    }
}

/// # Safety
/// The host passes a readable input buffer returned by alloc.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn section(ptr: *const u8, len: u32) -> u64 {
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
    let input = std::str::from_utf8(bytes).unwrap_or_default();
    if input.contains(r#""last":"snippet""#) && input.contains(r#""values":null"#) {
        return output(br#"{"title":"Stamp report","columns":["Saved"],"rows":[["snippet"]]}"#);
    }
    if input.contains(r#""hook":"snippet""#) {
        return output(br#"{"title":"Stamp report","columns":["Hook","Result"],"rows":[["snippet","Hello from Stamp"]]}"#);
    }
    if input.contains(r#""hook":"render""#) {
        return output(br#"{"title":"Stamp report","columns":["Hook","Result"],"rows":[["render","<!-- Stamp -->"]]}"#);
    }
    output(br#"{"title":"Stamp report","columns":["Hook","Result"],"rows":[["render","<!-- Stamp -->"],["snippet","Hello from Stamp"]]}"#)
}

#[unsafe(no_mangle)]
pub extern "C" fn dashboard(_ptr: *const u8, _len: u32) -> u64 {
    output(b"Stamp is enabled.\nRendered pages include <!-- Stamp -->.")
}

/// # Safety
/// The host passes a readable input buffer returned by alloc.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn render(ptr: *const u8, len: u32) -> u64 {
    let input = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
    let mut html = input.to_vec();
    html.extend_from_slice(b"<!-- Stamp -->");
    output(html.leak())
}
