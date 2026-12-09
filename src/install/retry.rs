use std::fs;

/// Windows may keep a terminated executable open briefly. Retry sharing and access errors only.
pub(crate) fn retry_file_operation<T>(mut operation: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..30 {
        match operation() {
            Err(e) if matches!(e.raw_os_error(), Some(32 | 5)) => {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            result => return result,
        }
    }
    operation()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn a_released_sharing_lock_allows_the_operation_to_finish() {
        let mut attempts = 0;
        let result = retry_file_operation(|| {
            attempts += 1;
            if attempts == 1 { Err(Error::from_raw_os_error(32)) } else { Ok(7) }
        });
        assert_eq!(result.unwrap(), 7);
        assert_eq!(attempts, 2);
    }

    #[test]
    fn unrelated_errors_are_returned_immediately() {
        let mut attempts = 0;
        let result = retry_file_operation(|| {
            attempts += 1;
            Err::<(), _>(Error::from(ErrorKind::InvalidInput))
        });
        assert_eq!(result.unwrap_err().kind(), ErrorKind::InvalidInput);
        assert_eq!(attempts, 1);
    }
}

// Historical versions shared a path with a third-party program. Ownership there is ambiguous.
pub(crate) fn remove_owned_file(dir: &std::path::Path, name: &str) -> Result<(), String> {
    let exe = dir.join(name);
    if let Err(e) = retry_file_operation(|| fs::remove_file(&exe))
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(format!("{}: {e}", exe.display()));
    }
    match fs::remove_dir(dir) {
        Ok(()) => Ok(()),
        Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty) => Ok(()),
        Err(e) => Err(format!("{}: {e}", dir.display())),
    }
}

#[cfg(test)]
mod disk_tests {
    use super::*;
    use std::fs;

    #[test]
    fn uninstall_preserves_neighbouring_and_extra_files() {
        let root = std::env::temp_dir().join(format!("winrust-disk-test-{}", std::process::id()));
        let legacy = root.join("WizTree");
        let private = root.join("winrust-disk");
        fs::create_dir_all(&legacy).unwrap();
        fs::create_dir_all(&private).unwrap();
        fs::write(legacy.join("WizTree.exe"), b"third party").unwrap();
        fs::write(private.join("notes"), b"keep").unwrap();
        fs::write(private.join("winrust-disk.exe"), b"owned").unwrap();
        remove_owned_file(&private, "winrust-disk.exe").unwrap();
        remove_owned_file(&private, "winrust-disk.exe").unwrap();
        assert!(!private.join("winrust-disk.exe").exists());
        assert_eq!(fs::read(private.join("notes")).unwrap(), b"keep");
        assert_eq!(fs::read(legacy.join("WizTree.exe")).unwrap(), b"third party");
        fs::remove_dir_all(root).unwrap();
    }
}
