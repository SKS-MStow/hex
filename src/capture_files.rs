//! Labs › Copy a capture as its files: a written Annotate capture goes on the
//! clipboard as its summary, contact sheet, keyframes, and manifest, so one
//! paste attaches them all and the summary names no folder to open.

use std::path::Path;

/// Copies `bundle`'s files and folderless summary while the lab is on; false
/// leaves the caller to copy it as before. A failed write or clipboard call is
/// logged and reads false too, so the normal copy still happens.
pub(crate) fn copy_as_files(bundle: &Path) -> bool {
    if cfg!(test) || !crate::labs::copy_capture_files() {
        return false;
    }
    match write_and_copy(bundle) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(
                error = format!("{error:#}"),
                "could not copy the capture as its files"
            );
            false
        }
    }
}

fn write_and_copy(bundle: &Path) -> anyhow::Result<()> {
    let handoff = scrawl_capture::copy_files::prepare(bundle)?;
    scrawl_capture::win::clipboard::set_files_and_text(&handoff.files, Some(&handoff.text))
}

/// Pastes `bundle`'s folderless summary text inline, then attaches its contact
/// sheet and keyframes as image files while the lab is on. `None` leaves the
/// caller to run the default paste.
pub(crate) fn paste_as_images_and_text(bundle: &Path) -> Option<anyhow::Result<()>> {
    if cfg!(test) || !crate::labs::copy_capture_files() {
        return None;
    }
    Some(scrawl_capture::handoff::paste_bundle_images_and_text(
        bundle,
    ))
}
