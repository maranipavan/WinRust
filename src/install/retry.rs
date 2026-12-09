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
