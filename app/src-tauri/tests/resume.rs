use peroun_lib::{PtySpec, ResumeError, SessionMeta, resume_spec};
use std::path::{Path, PathBuf};

fn session(id: &str, cwd: &Path, parent: Option<&str>) -> SessionMeta {
    SessionMeta {
        id: id.to_string(),
        cwd: cwd.to_string_lossy().into_owned().into(),
        parent_id: parent.map(str::to_string),
        ..Default::default()
    }
}

#[test]
fn args_and_cwd() {
    let work = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let claude = PathBuf::from("/opt/tools/claude");
    let meta = session("abc-123", work.path(), None);
    let spec = resume_spec(&claude, &meta, home.path(), 120, 40).unwrap();
    assert_eq!(
        spec,
        PtySpec {
            program: claude,
            args: vec!["--resume".to_string(), "abc-123".to_string()],
            cwd: work.path().to_path_buf(),
            env: vec![],
            cols: 120,
            rows: 40,
        }
    );
}

#[test]
fn missing_cwd_falls_back_to_home() {
    let root = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let gone = root.path().join("does-not-exist");
    let meta = session("s-9", &gone, None);
    let spec = resume_spec(Path::new("/opt/tools/claude"), &meta, home.path(), 80, 24).unwrap();
    assert_eq!(spec.cwd, home.path().to_path_buf());
    assert_eq!(spec.args, vec!["--resume".to_string(), "s-9".to_string()]);
    assert_eq!((spec.cols, spec.rows), (80, 24));
}

#[test]
fn subagent_rejected() {
    let work = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let meta = session("child-1", work.path(), Some("parent-1"));
    let err = resume_spec(Path::new("/opt/tools/claude"), &meta, home.path(), 80, 24).unwrap_err();
    assert_eq!(err, ResumeError::Subagent);
}

#[test]
fn resume_prefers_project_cwd() {
    let project = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let mut meta = session("s-1", work.path(), None);
    meta.project_cwd = Some(project.path().to_string_lossy().into_owned());
    let spec = resume_spec(Path::new("/opt/tools/claude"), &meta, home.path(), 80, 24).unwrap();
    assert_eq!(spec.cwd, project.path().to_path_buf());
}

#[test]
fn resume_falls_back_to_cwd() {
    let root = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let mut meta = session("s-2", work.path(), None);
    meta.project_cwd = Some(root.path().join("gone").to_string_lossy().into_owned());
    let spec = resume_spec(Path::new("/opt/tools/claude"), &meta, home.path(), 80, 24).unwrap();
    assert_eq!(spec.cwd, work.path().to_path_buf());
}
