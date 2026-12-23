//! A Windows job object: child processes that must not outlive this one.
use std::os::windows::io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
use windows_sys::Win32::System::JobObjects::*;

/// A job whose processes all end when its last handle closes: when this value is dropped, and
/// also when the app quits or crashes, since Windows then closes the handle.
pub struct Job(OwnedHandle);

impl Job {
    pub fn new() -> Option<Job> {
        // SAFETY: both pointers may be null (default security, no name). A handle that is not null
        // is new and ours alone, so `OwnedHandle` may close it.
        let handle = unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return None;
            }
            OwnedHandle::from_raw_handle(h)
        };
        // SAFETY: a plain C struct of numbers and pointers, for which all zeroes is a valid value.
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: the handle is open, and `info` is the struct this class of information takes,
        // passed with its own size and alive for the call.
        let ok = unsafe {
            SetInformationJobObject(
                handle.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&info).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        (ok != 0).then_some(Job(handle))
    }

    /// Puts a process in the job. What it starts from then on is in it too.
    pub fn assign(&self, process: BorrowedHandle) -> bool {
        // SAFETY: both handles are open: one is owned by `self`, the other borrowed for the call.
        unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), process.as_raw_handle()) != 0 }
    }

    /// Ends every process in the job, at once.
    pub fn terminate(&self) {
        // SAFETY: the job handle is open while `self` lives.
        unsafe {
            TerminateJobObject(self.0.as_raw_handle(), 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Job;
    use std::os::windows::io::AsHandle;
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    fn ping() -> Child {
        Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// Whether it is gone well before its 30 seconds are up.
    fn ended(child: &mut Child) -> bool {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if child.try_wait().unwrap().is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = child.kill();
        false
    }

    #[test]
    fn processes_end_when_told_and_when_the_job_closes() {
        let (mut a, mut b) = (ping(), ping());
        let job = Job::new().unwrap();
        assert!(job.assign(a.as_handle()));
        job.terminate();
        assert!(ended(&mut a));
        let job = Job::new().unwrap();
        assert!(job.assign(b.as_handle()));
        drop(job);
        assert!(ended(&mut b));
    }
}
