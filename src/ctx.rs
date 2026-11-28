use std::env;

pub struct Ctx {
    pub status: i32,
    pub pipestatus: Vec<i32>,
    pub jobs: u32,
    pub duration_ms: u64,
    pub columns: usize,
    pub cwd: String,
    pub home: String,
    pub user: String,
    pub host: String,
    pub root: bool,
    pub ssh: bool,
    pub unhooked: bool,
}

impl Ctx {
    pub fn from_env() -> Ctx {
        let cwd = env::var("PWD")
            .ok()
            .filter(|p| p.starts_with('/'))
            .or_else(|| env::current_dir().ok().map(|p| p.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "/".into());
        Ctx {
            status: 0,
            pipestatus: vec![],
            jobs: 0,
            duration_ms: 0,
            columns: env::var("COLUMNS").ok().and_then(|c| c.parse().ok()).unwrap_or(0),
            cwd,
            home: crate::util::home().to_string_lossy().into_owned(),
            user: crate::util::username(),
            host: crate::util::hostname(),
            root: unsafe { libc::geteuid() } == 0,
            ssh: env::var_os("SSH_CONNECTION").is_some() || env::var_os("SSH_TTY").is_some(),
            unhooked: false,
        }
    }

    /// Parse `prompt` arguments. Unknown flags are ignored so an older init script
    /// never breaks a newer binary (or vice versa).
    pub fn from_args(args: &[String]) -> Ctx {
        let mut c = Ctx::from_env();
        let mut i = 0;
        while i < args.len() {
            let v = args.get(i + 1).map(|s| s.as_str()).unwrap_or("");
            match args[i].as_str() {
                "--status" => c.status = v.trim().parse().unwrap_or(0),
                "--pipestatus" => {
                    c.pipestatus = v.split_whitespace().filter_map(|x| x.parse().ok()).collect()
                }
                "--jobs" => c.jobs = v.trim().parse().unwrap_or(0),
                "--duration" => c.duration_ms = v.trim().parse().unwrap_or(0),
                "--columns" => c.columns = v.trim().parse().unwrap_or(c.columns),
                "--unhooked" => {
                    c.unhooked = true;
                    i += 1;
                    continue;
                }
                _ => {
                    i += 1;
                    continue;
                }
            }
            i += 2;
        }
        c
    }
}
