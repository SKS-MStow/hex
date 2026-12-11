//! Labs › Copy a capture as its files: what a written capture puts on the
//! clipboard when it pastes as attachments instead of a summary that names a
//! folder. The words, the contact sheet, every keyframe, and the manifest go
//! as files, with the same words as text for an app that takes no files.

use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result};

/// The summary written for attachments, beside `summary.md`.
pub const TRANSCRIPT: &str = "transcript.md";

/// `sketch::LOOK_AT_IMAGES` for a reader who got the images as attachments.
const LOOK_AT_ATTACHED: &str = "Look at the attached {contact_sheet} and frame images before changing anything: the marks and words only make sense on the images, which can show more than the text does.";

/// A capture as clipboard content.
#[derive(Debug)]
pub struct Handoff {
    /// The summary, naming no folder.
    pub text: String,
    /// `transcript.md`, the contact sheet, the keyframes in order, then the
    /// manifest.
    pub files: Vec<PathBuf>,
}

/// Writes `transcript.md` into `bundle_dir`, atomically, and lists the files
/// a paste attaches. The heavy media (video, audio, full and clean frames)
/// stays out, as in a light zip copy.
pub fn prepare(bundle_dir: &Path) -> Result<Handoff> {
    let (directory, bundle) = crate::handoff::load_bundle(bundle_dir)?;
    let text = attached_summary(&bundle);
    let transcript = directory.join(TRANSCRIPT);
    let temp = directory.join(format!(
        ".{}.{TRANSCRIPT}.tmp",
        crate::pipeline::make_bundle_id()
    ));
    let written = fs::write(&temp, &text).and_then(|()| fs::rename(&temp, &transcript));
    if let Err(error) = written {
        let _ = fs::remove_file(&temp);
        return Err(error).with_context(|| format!("Could not write {}", transcript.display()));
    }
    let mut files = vec![transcript];
    files.extend(images(&directory, &bundle));
    if let Some(manifest) =
        scrawl_router::bundle::manifest_name(&directory).and_then(|name| inside(&directory, name))
    {
        files.push(manifest);
    }
    Ok(Handoff { text, files })
}

/// Lists only the capture's contact sheet and keyframes alongside its
/// folderless summary text, without writing `transcript.md` or attaching the
/// manifest. Used by two-step paste, where the text goes inline and the images
/// follow as attachments.
pub fn prepare_images(bundle_dir: &Path) -> Result<Handoff> {
    let (directory, bundle) = crate::handoff::load_bundle(bundle_dir)?;
    let text = attached_summary(&bundle);
    let files = images(&directory, &bundle);
    Ok(Handoff { text, files })
}

/// The contact sheet (when the capture has keyframes) followed by `frames/`.
fn images(directory: &Path, bundle: &crate::model::ScrawlBundle) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if !bundle.keyframes.is_empty()
        && let Some(sheet) = inside(directory, &bundle.contact_sheet)
    {
        files.push(sheet);
    }
    files.extend(frames(&directory.join("frames")));
    files
}

/// The capture's summary with no folder in its header, and with the line that
/// sends the reader to that folder pointing at the attachments instead.
pub fn attached_summary(bundle: &crate::model::ScrawlBundle) -> String {
    let summary = crate::sketch::summary_markdown(bundle, Path::new(""));
    let (header, rest) = summary.split_once('\n').unwrap_or((&summary, ""));
    // The header ends with the folder; brackets inside it are escaped, so an
    // empty folder leaves exactly this suffix.
    let header = header
        .strip_suffix(" · ]")
        .map_or_else(|| header.to_owned(), |head| format!("{head}]"));
    let in_folder = crate::sketch::LOOK_AT_IMAGES.replace("{contact_sheet}", &bundle.contact_sheet);
    let attached = LOOK_AT_ATTACHED.replace("{contact_sheet}", &bundle.contact_sheet);
    format!("{header}\n{}", rest.replacen(&in_folder, &attached, 1))
}

/// `relative` under `directory` when it names a regular file there: a
/// manifest could name a path outside the bundle, or a link to one.
fn inside(directory: &Path, relative: &str) -> Option<PathBuf> {
    let relative = Path::new(relative);
    if !relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return None;
    }
    let path = directory.join(relative);
    fs::symlink_metadata(&path)
        .is_ok_and(|meta| meta.is_file())
        .then_some(path)
}

/// The regular files of `frames/`, by name.
fn frames(directory: &Path) -> Vec<PathBuf> {
    let Ok(items) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut frames: Vec<PathBuf> = items
        .filter_map(Result::ok)
        .filter(|item| item.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|item| item.path())
        .collect();
    frames.sort();
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            use std::time::{SystemTime, UNIX_EPOCH};
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "scrawl-copy-files-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn bundle(&self, contact_sheet: &str) -> PathBuf {
            let path = self.0.join("1234.scrawl");
            fs::create_dir_all(path.join("frames")).unwrap();
            fs::create_dir_all(path.join("frames-full")).unwrap();
            let keyframes: Vec<_> = [0, 1_000]
                .into_iter()
                .enumerate()
                .map(|(index, t)| {
                    let file = format!("frames/frame-{index:03}.png");
                    fs::write(path.join(&file), b"fixture png").unwrap();
                    serde_json::json!({"index": index, "t": t, "reason": "initial", "file": file, "event": ""})
                })
                .collect();
            let bundle = serde_json::json!({
                "version": 1, "id": "1234", "createdAtMs": 1, "durationMs": 2_000,
                "target": {"mode": "display", "displayId": 1,
                    "frame": {"x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0, "scale": 1.0}},
                "transcript": {"source": "none", "text": "", "segments": []},
                "strokes": [], "marks": [], "events": [], "keyframes": keyframes,
                "contactSheet": contact_sheet
            });
            fs::write(
                path.join("scrawl.json"),
                serde_json::to_vec(&bundle).unwrap(),
            )
            .unwrap();
            fs::write(path.join("summary.md"), "stale").unwrap();
            fs::write(path.join("contact-sheet.png"), b"sheet").unwrap();
            fs::write(path.join("audio.wav"), b"heavy").unwrap();
            fs::write(path.join("recording.mp4"), b"heavy").unwrap();
            fs::write(path.join("frames-full/frame-000.png"), b"heavy").unwrap();
            path
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(bundle: &Path, files: &[PathBuf]) -> Vec<String> {
        let root = scrawl_router::bundle::plain_path(bundle.canonicalize().unwrap());
        files
            .iter()
            .map(|file| {
                file.strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect()
    }

    #[test]
    fn a_capture_copies_as_its_light_files_and_a_folderless_summary() {
        let fixture = Fixture::new();
        let bundle = fixture.bundle("contact-sheet.png");

        let handoff = prepare(&bundle).unwrap();

        assert_eq!(
            names(&bundle, &handoff.files),
            [
                "transcript.md",
                "contact-sheet.png",
                "frames/frame-000.png",
                "frames/frame-001.png",
                "scrawl.json"
            ]
        );
        let header = handoff.text.lines().next().unwrap();
        assert!(header.starts_with("[hex-annotate "), "{header}");
        assert!(
            header.ends_with(']') && !header.ends_with(" · ]"),
            "{header}"
        );
        assert!(!handoff.text.contains(&*bundle.to_string_lossy()));
        assert!(!handoff.text.contains("in that folder"));
        assert!(
            handoff
                .text
                .contains("Look at the attached contact-sheet.png and frame images")
        );
        assert_eq!(
            fs::read_to_string(bundle.join(TRANSCRIPT)).unwrap(),
            handoff.text
        );
        // The capture's own summary still names its folder.
        assert_eq!(
            fs::read_to_string(bundle.join("summary.md")).unwrap(),
            "stale"
        );
    }

    #[test]
    fn a_contact_sheet_outside_the_capture_is_left_out() {
        let fixture = Fixture::new();
        fs::write(fixture.0.join("elsewhere.png"), b"not ours").unwrap();
        let bundle = fixture.bundle("../elsewhere.png");

        assert!(inside(&bundle, "../elsewhere.png").is_none());
        assert!(prepare(&bundle).is_err());
        assert!(prepare_images(&bundle).is_err());
    }

    #[test]
    fn a_capture_pastes_as_its_images_and_folderless_summary() {
        let fixture = Fixture::new();
        let bundle = fixture.bundle("contact-sheet.png");

        let handoff = prepare_images(&bundle).unwrap();

        assert_eq!(
            names(&bundle, &handoff.files),
            [
                "contact-sheet.png",
                "frames/frame-000.png",
                "frames/frame-001.png"
            ]
        );
        assert!(!bundle.join(TRANSCRIPT).exists());
        assert!(!handoff.text.contains(&*bundle.to_string_lossy()));
        assert!(
            handoff
                .text
                .contains("Look at the attached contact-sheet.png and frame images")
        );
    }
}
