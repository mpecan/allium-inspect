//! A published page: the browser interface and every answer it would have
//! asked the server for, written to a directory any static host can serve.
//!
//! `allium-inspect --export <DIR>` writes it, and GitHub Pages is the host it
//! is shaped for: no server, no fallback route, and a site under `/<repo>/`
//! rather than at the root.
//!
//! What is fixed for a given spec is written as a file under `data/`, cut by
//! the same code the routes use, so a published page shows exactly what the
//! local tool shows. What is not fixed — a simulator step, a text search — is
//! answered in the browser by `inspect-engine` compiled to WebAssembly, which
//! reads `data/engine.json`: the text of every spec file and the digest the
//! rest of the page is stamped with.
//!
//! Everything written here is published. Paths in it are the ones the
//! inspection was built from, so the caller builds it from paths relative to
//! the project; [`export`] refuses an absolute one rather than putting
//! somebody's home directory on the internet.

use std::{
    fs,
    io::{self, ErrorKind},
    path::Path,
};

use inspect_engine::{Bundle, SpecFile};
use inspect_model::ModuleDetail;
use serde::Serialize;

use crate::{
    routes::{Assets, Health},
    state::Inspection,
};

/// What [`export`] wrote, for the command to report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported {
    pub modules: usize,
    pub pictures: usize,
}

/// `data/site.json`: what the page needs to find the rest.
///
/// Module names come from file names and can hold anything a file name can, so
/// the per-module files are numbered and this says which number is which,
/// rather than the browser and this file each having to spell a name the same
/// way.
#[derive(Debug, Serialize)]
struct Site<'a> {
    digest: &'a str,
    modules: Vec<&'a str>,
}

/// The marker `index.html` carries on a published page.
///
/// The interface reads it to answer from `data/` and the engine instead of a
/// server. A tag rather than a separate build, so the bundle in the binary and
/// the bundle on the page are the same bytes.
pub const PUBLISHED: &str = r#"<meta name="allium-inspect" content="published">"#;

/// The engine module, which an interface built without it lacks.
const ENGINE: &str = "engine/inspect_engine_bg.wasm";

/// Write the published page for `inspection` into `into`.
///
/// # Errors
///
/// When the interface was not built into this binary, when a path in the
/// inspection is absolute, or when a file cannot be written.
pub fn export(inspection: &Inspection, into: &Path) -> io::Result<Exported> {
    let files = spec_files(inspection)?;
    write_interface(into)?;
    write_data(inspection, files, into)
}

/// Every spec file's path and text, refusing a path that is not relative.
fn spec_files(inspection: &Inspection) -> io::Result<Vec<SpecFile>> {
    let mut files = Vec::new();
    for module in inspection.modules() {
        let Some(source) = inspection.source(module) else { continue };
        if Path::new(&source.path).is_absolute() {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                format!(
                    "`{}` is an absolute path, and everything exported is published; \
                     export from paths relative to the project",
                    source.path
                ),
            ));
        }
        files.push(SpecFile { path: source.path.clone(), text: source.text.clone() });
    }
    Ok(files)
}

/// Everything under `data/`.
fn write_data(inspection: &Inspection, files: Vec<SpecFile>, into: &Path) -> io::Result<Exported> {
    let modules: Vec<&str> = inspection.modules().collect();
    let data = into.join("data");
    write_json(
        &data.join("site.json"),
        &Site { digest: &inspection.digest, modules: modules.clone() },
    )?;
    write_json(&data.join("health.json"), &Health::of(inspection, None, 0))?;
    write_json(&data.join("outline.json"), &inspection.outline)?;
    write_json(&data.join("journeys.json"), inspection.journeys())?;
    write_json(&data.join("engine.json"), &Bundle { digest: inspection.digest.clone(), files })?;
    for (index, module) in modules.iter().enumerate() {
        if let Some(detail) = ModuleDetail::of(&inspection.graph, module, &inspection.digest) {
            write_json(&data.join(format!("detail/{index}.json")), &detail)?;
        }
        if let Some(source) = inspection.source(module) {
            write_json(&data.join(format!("source/{index}.json")), source)?;
        }
    }
    let pictures = write_pictures(inspection, &data.join("evidence"))?;
    Ok(Exported { modules: modules.len(), pictures })
}

/// The built interface, with `index.html` marked as published.
///
/// Its asset paths are already relative (`base` in `ui/vite.config.ts`), which
/// is what lets a project page live under `/<repo>/`.
fn write_interface(into: &Path) -> io::Result<()> {
    let index = Assets::get("index.html").ok_or_else(|| {
        io::Error::new(
            ErrorKind::NotFound,
            "the interface was not built into this binary; run `just build`",
        )
    })?;
    if Assets::get(ENGINE).is_none() {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            "the interface in this binary was built without the browser engine, so a \
             published page could not simulate or search; run `just build`",
        ));
    }
    for name in Assets::iter() {
        // A source map helps whoever debugs the bundle, which is not a reader
        // of a published page, and it is most of the bundle's weight.
        if name.ends_with(".map") {
            continue;
        }
        let Some(file) = Assets::get(&name) else { continue };
        write(&into.join(name.as_ref()), &file.data)?;
    }
    let html = String::from_utf8_lossy(&index.data).replacen(
        "</head>",
        &format!("  {PUBLISHED}\n  </head>"),
        1,
    );
    write(&into.join("index.html"), html.as_bytes())?;
    // GitHub Pages runs Jekyll unless told not to, and Jekyll drops files
    // whose names start with an underscore.
    write(&into.join(".nojekyll"), b"")
}

/// Every picture a sealed frame names that is on disk, under its own name.
fn write_pictures(inspection: &Inspection, into: &Path) -> io::Result<usize> {
    let evidence = inspection.evidence();
    let Some(manifest) = &evidence.manifest else { return Ok(0) };
    let mut written = 0;
    for frame in &manifest.frames {
        // The manifest is the allowlist, as for the route: a name is looked up,
        // never joined to a path on trust. `picture` refuses one that is not
        // a plain file under the evidence directory.
        let Some(path) = evidence.picture(&frame.image) else { continue };
        let Some(name) = Path::new(&frame.image).file_name() else { continue };
        if name != frame.image.as_str() {
            continue;
        }
        write(&into.join(name), &fs::read(&path)?)?;
        written += 1;
    }
    Ok(written)
}

fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> io::Result<()> {
    let text = serde_json::to_vec(value).map_err(io::Error::other)?;
    write(path, &text)
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use inspect_journey::evidence::manifest::Manifest;
    use serde_json::Value;

    use super::*;
    use crate::{Evidence, state::ModuleSource};

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir()
            .join(format!("inspect-server-export-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("a scratch directory");
        root
    }

    fn source(module: &str, path: &str) -> ModuleSource {
        ModuleSource {
            digest: String::new(),
            module: module.to_owned(),
            path: path.to_owned(),
            text: format!("-- {module}\n"),
        }
    }

    fn inspection(paths: &[(&str, &str)]) -> Inspection {
        Inspection::from_parts(
            inspect_model::SpecGraph::new("allium-parser 3.10.0"),
            paths.iter().map(|(module, path)| source(module, path)).collect(),
        )
    }

    fn read_json(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).expect("written")).expect("JSON")
    }

    fn written(inspection: &Inspection, into: &Path) -> Exported {
        let files = spec_files(inspection).expect("relative paths");
        write_data(inspection, files, into).expect("the data is written")
    }

    #[test]
    fn each_module_is_numbered_and_the_site_file_says_which_is_which() {
        let into = scratch("numbered");
        let inspection = inspection(&[
            ("lending", "specs/lending.allium"),
            ("catalogue", "specs/catalogue.allium"),
        ]);
        let exported = written(&inspection, &into);
        assert_eq!(exported, Exported { modules: 2, pictures: 0 });

        let site = read_json(&into.join("data/site.json"));
        assert_eq!(site["modules"], serde_json::json!(["catalogue", "lending"]));
        assert_eq!(site["digest"], inspection.digest);
        let second = read_json(&into.join("data/source/1.json"));
        assert_eq!(second["module"], "lending");
        assert_eq!(second["text"], "-- lending\n");
    }

    #[test]
    fn every_fixed_answer_is_written_as_the_route_gives_it() {
        let into = scratch("answers");
        let inspection = inspection(&[("catalogue", "specs/catalogue.allium")]);
        written(&inspection, &into);
        assert_eq!(read_json(&into.join("data/outline.json"))["digest"], inspection.digest);
        let health = read_json(&into.join("data/health.json"));
        assert_eq!(health["revision"], 0, "a published page has never reloaded");
        assert_eq!(health["error"], Value::Null);
        assert_eq!(health["modules"], serde_json::json!(["catalogue"]));
        assert!(into.join("data/journeys.json").is_file());
    }

    #[test]
    fn the_engine_bundle_holds_every_spec_under_its_relative_path() {
        let into = scratch("bundle");
        let inspection = inspection(&[("catalogue", "specs/catalogue.allium")]);
        written(&inspection, &into);
        let bundle: Bundle =
            serde_json::from_slice(&fs::read(into.join("data/engine.json")).expect("written"))
                .expect("a bundle");
        assert_eq!(bundle.digest, inspection.digest);
        assert_eq!(
            bundle.files,
            [SpecFile {
                path: "specs/catalogue.allium".to_owned(),
                text: "-- catalogue\n".to_owned()
            }]
        );
    }

    #[test]
    fn an_absolute_path_is_refused_because_it_would_be_published() {
        let into = scratch("absolute");
        let absolute = std::env::temp_dir().join("home/someone/specs/catalogue.allium");
        let inspection = inspection(&[("catalogue", &absolute.to_string_lossy())]);
        let refused = export(&inspection, &into).expect_err("an absolute path");
        assert_eq!(refused.kind(), ErrorKind::InvalidInput);
        assert!(refused.to_string().contains("is an absolute path"), "{refused}");
        assert!(!into.join("data").exists(), "nothing is written before the refusal");
    }

    #[test]
    fn a_picture_a_sealed_frame_names_is_copied_and_one_it_does_not_is_not() {
        let into = scratch("pictures-out");
        let evidence_dir = scratch("pictures-in");
        fs::write(evidence_dir.join("shown.png"), b"png").expect("a picture");
        fs::write(evidence_dir.join("stray.png"), b"png").expect("a stray");
        let manifest: Manifest = serde_json::from_str(
            r#"{"version":1,"sealed_at":"now","walk":null,"frames":[
                {"step":"R.1","image":"shown.png","caption":null,"passed":true,"taken_at":"t","source":null,"said":"1. a step","tags":{}},
                {"step":"R.2","image":"missing.png","caption":null,"passed":true,"taken_at":"t","source":null,"said":"2. a step","tags":{}}
            ]}"#,
        )
        .expect("a manifest");
        let inspection =
            inspection(&[("catalogue", "specs/catalogue.allium")]).with_evidence(Evidence {
                manifest: Some(manifest),
                claims: Vec::new(),
                directory: Some(evidence_dir),
            });
        let exported = written(&inspection, &into);
        assert_eq!(exported.pictures, 1, "a frame whose file is missing is skipped");
        assert!(into.join("data/evidence/shown.png").is_file());
        assert!(!into.join("data/evidence/stray.png").exists(), "the manifest is the allowlist");
    }

    #[test]
    fn the_interface_is_written_marked_or_the_missing_build_is_named() {
        // The UI is built by `just build`, not by cargo, so this holds either
        // way, as the route test for the same assets does.
        let into = scratch("interface");
        match write_interface(&into) {
            Ok(()) => {
                let html = fs::read_to_string(into.join("index.html")).expect("written");
                assert!(html.contains(PUBLISHED), "the page is marked as published");
                assert!(!html.contains("=\"/assets"), "asset paths are relative: {html}");
                assert!(into.join(".nojekyll").is_file());
            }
            Err(error) => assert!(error.to_string().contains("run `just build`"), "{error}"),
        }
    }
}
