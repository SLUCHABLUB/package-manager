use crate::utilities::PROJECT_DIRECTORY;
use crate::utilities::assert::ResultExtension as _;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::thread;
use tiny_http::Method;
use tiny_http::Response;
use tiny_http::Server;

fn tar_fixture(path: &Path) -> Vec<u8> {
    const ARCHIVE_ROOT: &str = "";

    let mut builder = tar::Builder::new(Vec::new());

    builder.append_dir_all(ARCHIVE_ROOT, path).assert_ok();

    builder.into_inner().assert_ok()
}

// TODO: Generate the ports.

fn fixture_path(fixture: &str) -> PathBuf {
    let project_directory = Path::new(PROJECT_DIRECTORY);

    project_directory
        .join("tests/assets/fixtures")
        .join(fixture)
}

fn serve<R>(port: u16, mut response: impl FnMut(&Path) -> Response<R> + Send + 'static)
where
    R: Read,
{
    let server = Server::http(format!("0.0.0.0:{port}"))
        .map_err(anyhow::Error::from_boxed)
        .assert_ok();

    thread::spawn(move || {
        loop {
            let request = server.recv().assert_ok();

            assert_eq!(*request.method(), Method::Get);

            let path = Path::new(request.url());

            let response = response(path);

            request.respond(response).assert_ok();
        }
    });
}

pub fn serve_fixture(fixture: &str, port: u16) {
    let project_directory = Path::new(PROJECT_DIRECTORY);

    let fixture = project_directory
        .join("tests/assets/fixtures")
        .join(fixture);

    serve(port, move |path| {
        let path = path.strip_prefix("/").assert_ok();

        let full_path = fixture.join(path);

        assert!(full_path.is_file());

        let file = File::open(full_path).assert_ok();

        Response::from_file(file)
    });
}

pub fn serve_tared_fixture(fixture: &str, port: u16) {
    let path = fixture_path(fixture);
    let tarball = tar_fixture(&path);

    serve(port, move |path| {
        assert_eq!(path, "/");

        Response::from_data(tarball.clone())
    });
}
