use crate::utilities::PROJECT_DIRECTORY;
use crate::utilities::assert::ResultExtension as _;
use std::path::Path;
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

const TEST_SERVER_PORT: u16 = 1337;

pub fn serve_tared_fixture(fixture: &str) {
    let project_directory = Path::new(PROJECT_DIRECTORY);

    let fixture = project_directory
        .join("tests/assets/fixtures")
        .join(fixture);

    let tarball = tar_fixture(&fixture);

    let server = Server::http(format!("0.0.0.0:{TEST_SERVER_PORT}"))
        .map_err(anyhow::Error::from_boxed)
        .assert_ok();

    thread::spawn(move || {
        loop {
            let request = server.recv().assert_ok();

            assert_eq!(*request.method(), Method::Get);

            assert_eq!(request.url(), "/");

            request
                .respond(Response::from_data(tarball.clone()))
                .assert_ok();
        }
    });
}
