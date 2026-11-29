use super::*;
use anyhow::Result;
use mockito::Server;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_download_asset_success() -> Result<()> {
    let mut server = Server::new();
    let body = "fake binary content";
    let _m = server
        .mock("GET", "/test-asset")
        .with_status(200)
        .with_body(body)
        .create();

    let tmp_dir = tempdir()?;
    let download_to = tmp_dir.path().to_path_buf();
    let filename = "test-file.bin".to_string();
    let download_url = format!("{}/test-asset", server.url());

    let result = download_asset(&filename, &download_url, &download_to)?;

    assert!(result.exists());
    assert_eq!(result, download_to.join(&filename));
    assert_eq!(fs::read_to_string(result)?, body);

    Ok(())
}

#[test]
fn test_download_asset_replaces_existing_destination() -> Result<()> {
    let mut server = Server::new();
    let body = "replacement content";
    let _m = server
        .mock("GET", "/test-asset")
        .with_status(200)
        .with_body(body)
        .create();

    let tmp_dir = tempdir()?;
    let download_to = tmp_dir.path().to_path_buf();
    let filename = "test-file.bin".to_string();
    let destination = download_to.join(&filename);
    fs::write(&destination, "old content")?;
    let download_url = format!("{}/test-asset", server.url());

    let result = download_asset(&filename, &download_url, &download_to)?;

    assert_eq!(result, destination);
    assert_eq!(fs::read_to_string(result)?, body);

    Ok(())
}

#[cfg(unix)]
#[test]
fn test_download_asset_accepts_shared_writable_destinations_without_chmod() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    for mode in [0o755, 0o775] {
        let mut server = Server::new();
        let _m = server
            .mock("GET", "/test-asset")
            .with_status(200)
            .with_body("content")
            .create();
        let tmp_dir = tempdir()?;
        let download_to = tmp_dir.path().join("destination");
        fs::create_dir(&download_to)?;
        fs::set_permissions(&download_to, fs::Permissions::from_mode(mode))?;

        download_asset(
            &"test-file.bin".to_string(),
            &format!("{}/test-asset", server.url()),
            &download_to,
        )?;

        assert_eq!(
            fs::metadata(download_to)?.permissions().mode() & 0o777,
            mode
        );
    }
    Ok(())
}

#[test]
fn test_download_asset_http_error() -> Result<()> {
    let mut server = Server::new();
    let _m = server
        .mock("GET", "/error-asset")
        .with_status(404)
        .with_body("Not Found")
        .create();

    let tmp_dir = tempdir()?;
    let download_to = tmp_dir.path().to_path_buf();
    let filename = "error-file.bin".to_string();
    let download_url = format!("{}/error-asset", server.url());

    let result = download_asset(&filename, &download_url, &download_to);

    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(err_msg.contains("Download failed!"));
    assert!(err_msg.contains("404 Not Found"));
    assert!(err_msg.contains("Not Found"));

    Ok(())
}

#[test]
fn test_download_asset_invalid_url() -> Result<()> {
    let tmp_dir = tempdir()?;
    let download_to = tmp_dir.path().to_path_buf();
    let filename = "invalid-url.bin".to_string();
    let download_url = "http://invalid.url.that.does.not.exist.local".to_string();

    let result = download_asset(&filename, &download_url, &download_to);

    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Cannot initiate download")
    );

    Ok(())
}

#[test]
#[cfg(unix)]
fn test_download_asset_fs_error() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let mut server = Server::new();
    let _m = server
        .mock("GET", "/test-asset")
        .with_status(200)
        .with_body("content")
        .create();

    let tmp_dir = tempdir()?;
    let download_to = tmp_dir.path().join("no-permission");
    fs::create_dir_all(&download_to)?;

    // Set directory to read-only to trigger failure when creating file inside it
    let mut perms = fs::metadata(&download_to)?.permissions();
    perms.set_mode(0o555); // Read and execute only
    fs::set_permissions(&download_to, perms.clone())?;

    let filename = "test-file.bin".to_string();
    let download_url = format!("{}/test-asset", server.url());

    let result = download_asset(&filename, &download_url, &download_to);

    // Cleanup permissions so tempdir can be deleted
    perms.set_mode(0o755);
    let _ = fs::set_permissions(&download_to, perms);

    assert!(result.is_err());
    assert!(result.is_err());
    assert!(!download_to.join(&filename).exists());
    assert_eq!(fs::read_dir(&download_to)?.count(), 0);

    Ok(())
}

#[test]
fn test_download_rejects_asset_paths_outside_download_directory() {
    let directory = Path::new("/tmp/downloads");
    for filename in [
        "../sentinel",
        "/tmp/sentinel",
        "nested/file",
        "..",
        r"nested\file",
    ] {
        assert!(safe_asset_path(directory, filename).is_err(), "{filename}");
    }
}

#[test]
fn test_download_accepts_asset_basename() {
    assert_eq!(
        safe_asset_path(Path::new("/tmp/downloads"), "tool.tar.gz").unwrap(),
        Path::new("/tmp/downloads/tool.tar.gz")
    );
}
