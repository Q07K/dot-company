//! 한 층의 파일: `company.json`, `chats/<id>.jsonl`, `meetings/<번호>.json`, `hooks/<id>/`.

use crate::{
    chat::Entry,
    employee::{Employee, EmployeeId, Former, Job},
    meeting::Meeting,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs, io,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanyFile {
    pub version: u32,
    pub hook_port: Option<u16>,
    pub name: String,
    pub folder: PathBuf,
    /// 이 회사 직원 모두에게 알릴 것.
    pub notes: String,
    /// 입은 테마의 아이디. 비었으면 기본 테마.
    #[serde(default)]
    pub theme: String,
    pub employees: Vec<Employee>,
    /// 모든 직원의 직무가 여기에 있음.
    #[serde(default = "Job::basics")]
    pub jobs: Vec<Job>,
    #[serde(default)]
    pub former: Vec<Former>,
}

impl CompanyFile {
    /// 목록에 없는 직무면 지시 글을 비운 채로 더함.
    pub fn add_job(&mut self, name: &str) {
        if !self.jobs.iter().any(|j| j.name == name) {
            self.jobs.push(Job {
                name: name.into(),
                text: String::new(),
            });
        }
    }
}

impl Default for CompanyFile {
    fn default() -> Self {
        Self {
            version: VERSION,
            hook_port: None,
            name: String::new(),
            folder: PathBuf::new(),
            notes: String::new(),
            theme: String::new(),
            employees: vec![],
            jobs: Job::basics(),
            former: vec![],
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// 읽을 수 없는 파일은 덮어쓰지 않고 그대로 둠.
    #[error("{} 파일을 읽을 수 없어요", path.display())]
    Broken { path: PathBuf },
    #[error(transparent)]
    Io(#[from] io::Error),
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn open(dir: PathBuf) -> io::Result<Store> {
        fs::create_dir_all(dir.join("chats"))?;
        fs::create_dir_all(dir.join("meetings"))?;
        Ok(Store { dir })
    }

    pub fn load(&self) -> Result<CompanyFile, StoreError> {
        let path = self.dir.join("company.json");
        let mut c: CompanyFile = load_json(&path)?.unwrap_or_default();
        if c.version != VERSION {
            return Err(StoreError::Broken { path });
        }
        // 인사팀이 생기기 전의 직원은 명부의 차례가 모습이었고 직무는 이름뿐이었음
        for (n, e) in c.employees.iter_mut().enumerate() {
            e.look.get_or_insert(n);
        }
        let roles: Vec<_> = c.employees.iter().map(|e| e.role.clone()).collect();
        roles.iter().for_each(|r| c.add_job(r));
        Ok(c)
    }

    pub fn save(&self, c: &CompanyFile) -> io::Result<()> {
        save_json(&self.dir.join("company.json"), c)
    }

    pub fn append(&self, id: &EmployeeId, e: &Entry) -> io::Result<()> {
        let mut f = fs::OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(self.chat_path(id))?;
        let mut line = serde_json::to_vec(e)?;
        line.push(b'\n');
        // 쓰다 만 줄이 있으면 새 줄과 붙지 않게 끊음
        if f.metadata()?.len() > 0 {
            let mut last = [0];
            f.seek(SeekFrom::End(-1))?;
            f.read_exact(&mut last)?;
            if last != *b"\n" {
                line.insert(0, b'\n');
            }
        }
        f.write_all(&line)
    }

    /// 읽을 수 없는 줄은 건너뜀.
    pub fn entries(&self, id: &EmployeeId) -> io::Result<Vec<Entry>> {
        let bytes = match fs::read(self.chat_path(id)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            r => r?,
        };
        Ok(bytes
            .split(|&b| b == b'\n')
            .filter_map(|l| serde_json::from_slice(l).ok())
            .collect())
    }

    /// 지난 회의와 다음 회의의 번호. 읽을 수 없는 회의는 빼지만 그 번호를 다시 쓰지 않음.
    pub fn meetings(&self) -> io::Result<(Vec<Meeting>, u32)> {
        let (mut all, mut last) = (vec![], 0);
        for f in fs::read_dir(self.dir.join("meetings"))? {
            let path = f?.path();
            let stem = path.file_stem().and_then(|s| s.to_str());
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Some(number) = stem.and_then(|s| s.parse::<u32>().ok()) else {
                continue;
            };
            last = last.max(number);
            if let Ok(Some(m)) = load_json(&path) {
                all.push(m);
            }
        }
        all.sort_by_key(|m: &Meeting| m.number);
        Ok((all, last + 1))
    }

    pub fn save_meeting(&self, m: &Meeting) -> io::Result<()> {
        let name = format!("{}.json", m.number);
        save_json(&self.dir.join("meetings").join(name), m)
    }

    pub fn hook_dir(&self, id: &EmployeeId) -> PathBuf {
        self.dir.join("hooks").join(id.as_str())
    }

    /// 해고한 직원의 역할 파일과 훅 설정을 지움. 대화 파일은 되찾을 수 있게 그대로 둠.
    pub fn remove_desk(&self, id: &EmployeeId) -> io::Result<()> {
        match fs::remove_dir_all(self.hook_dir(id)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }

    fn chat_path(&self, id: &EmployeeId) -> PathBuf {
        self.dir.join("chats").join(format!("{id}.jsonl"))
    }
}

/// 파일이 없으면 None.
pub(crate) fn load_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, StoreError> {
    let bytes = match fs::read(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        r => r?,
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| StoreError::Broken { path: path.into() })
}

/// 쓰다가 꺼져도 옛 파일이 남게, 다른 이름으로 쓰고 바꿈.
pub(crate) fn save_json<T: Serialize>(path: &Path, v: &T) -> io::Result<()> {
    let temp = path.with_extension("json.new");
    let mut f = fs::File::create(&temp)?;
    f.write_all(&serde_json::to_vec_pretty(v)?)?;
    f.sync_all()?;
    drop(f);
    fs::rename(temp, path)
}

#[cfg(test)]
mod tests;
