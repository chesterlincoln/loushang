//! 按当前会话边界列出待审 Skill 根。由受信宿主核准，再经同一 [Library] 发现。
//! 宿主从授权开始至调用返回要保持会话、策略和路径映射稳定。路径与正文不得直接写入日志。
use super::super::Package;
use super::{
    Error as Discovery, Library, MAX_ROOT_PATH_BYTES, MAX_ROOTS, Plan, Policy, Rank, Root, Stop,
};
use std::{
    io::ErrorKind,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

/// 仅提示迁移，不据此推断同一路径是否另获批准。
pub const MIGRATION: &str = "项目 skills/ 已退出本层默认入口。请另查本次根清单，确认仍需迁移的规则后再移到 .agents/skills 或 .loushang/skills。";
#[derive(Clone, Copy)]
/// 宿主提供的当前会话快照。所有路径必须为规范的绝对路径，cwd 与明确界限分开表达。
pub struct Input<'a> {
    pub cwd: &'a Path,
    /// 独立授予的最远上行位置。缺省时必须许可检查全部必要祖先。
    pub boundary: Option<&'a Path>,
    pub user_home: &'a Path,
    /// 由宿主解析的平台目录。缺省使用 user_home/.loushang。
    pub platform_home: Option<&'a Path>,
    /// 用户资源父目录，只派生各自的 skills 子目录。
    pub resources: &'a [&'a Path],
    /// 临时专用目录本身，全部必需。
    pub temporary: &'a [&'a Path],
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// 来源角色。显式来源下标对应各自的输入切片。
pub enum Kind {
    Temporary(usize),
    ProjectShared,
    ProjectPrivate,
    UserShared,
    Platform,
    Configured(usize),
}
/// 待审的专用根。仅临时目录必需，其他根允许缺席。
pub struct Site {
    pub path: PathBuf,
    pub kind: Kind,
    pub rank: Rank,
    pub required: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// 候选 Git 标记的形状，不能证明可信。
pub enum Marker {
    Directory,
    File,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// 最远项目层采用的边界依据。
pub enum End {
    Explicit,
    Git(Marker),
    Cwd,
}
/// 逐项核准元数据、独立 Git 证明、旧目录探测、根读取或继续操作。任一拒绝中止。
pub enum Check<'a> {
    /// 核准目录元数据，git 决定是否包含本层标记。
    Inspect {
        dir: &'a Path,
        distance: u16,
        git: bool,
    },
    /// 用独立事实证明此处是当前工作的可信 Git 边界。
    Trust { dir: &'a Path, marker: Marker },
    /// 仅检查旧目录项，不授权打开其中的文件。
    Legacy { dir: &'a Path, distance: u16 },
    /// 对照用户原请求逐根复核，允许本次发现读取并冻结该根。
    Read { index: usize, site: &'a Site },
    /// 合作式中止点。重查主体、撤权和期限。
    Continue,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// 无效输入字段或派生根下标。
pub enum Field {
    Cwd,
    Boundary,
    UserHome,
    PlatformHome,
    Resource(usize),
    Temporary(usize),
    Site(usize),
}
#[derive(Debug, PartialEq, Eq)]
/// 仅携带受限分类和位置。观察变化或拒绝后重新发起请求。
pub enum Error {
    Invalid(Field),
    Boundary,
    TooMany,
    Overlap(usize, usize),
    Metadata(u16, ErrorKind),
    UnsafeMarker(u16),
    Changed(u16),
    Stopped(Stop),
    Discovery(Discovery),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "skill roots {self:?}")
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Discovery(e) => Some(e),
            _ => None,
        }
    }
}
type ResultOf<T> = Result<T, Error>;
type Guard<'a> = dyn FnMut(Check<'_>) -> Result<(), Stop> + 'a;

mod boundary;
#[cfg(test)]
mod fixtures;
use boundary::{Evidence, Open, open_dir};

/// 一次待审清单及边界观察。宿主保持会话、策略、路径稳定，变化时丢弃本清单。
pub struct Layout {
    cwd: PathBuf,
    project: PathBuf,
    end: End,
    observations: Vec<Evidence>,
    sites: Vec<Site>,
    migrations: Vec<u16>,
}
impl Layout {
    /// 按核准顺序给出根。下标对应同次报告的 roots。
    pub fn sites(&self) -> &[Site] {
        &self.sites
    }
    /// 发现旧目录的项目层距离。仅限提醒。
    pub fn migrations(&self) -> &[u16] {
        &self.migrations
    }
    /// 最远项目层，包含此目录。
    pub fn project(&self) -> &Path {
        &self.project
    }
    /// 为何停止向上查找。
    pub fn end(&self) -> End {
        self.end
    }
    /// 仅检查经核准的目录元数据。无明确界限或可信 Git 时仅对 cwd 生成项目根。
    pub fn resolve(
        input: Input<'_>,
        mut check: impl FnMut(Check<'_>) -> Result<(), Stop>,
    ) -> ResultOf<Self> {
        Self::resolve_with(input, &mut check, &open_dir)
    }
    fn resolve_with(input: Input<'_>, check: &mut Guard<'_>, open: &Open<'_>) -> ResultOf<Self> {
        input.validate()?;
        let mut layout = Self::probe(input, check, open)?;
        layout.sites = layout.collect_sites(input)?;
        layout.migrations = layout.observe_legacy(check, open)?;
        check(Check::Continue).map_err(Error::Stopped)?;
        Ok(layout)
    }

    fn layers(&self) -> usize {
        if self.end == End::Cwd {
            1
        } else {
            self.observations.len()
        }
    }

    fn collect_sites(&self, input: Input<'_>) -> ResultOf<Vec<Site>> {
        let mut sites = Vec::new();
        for (index, path) in input.temporary.iter().enumerate() {
            add(
                &mut sites,
                path.to_path_buf(),
                Kind::Temporary(index),
                Rank::Temporary,
            )?;
        }
        for (distance, dir) in self.cwd.ancestors().take(self.layers()).enumerate() {
            let rank = Rank::Project(distance as u16);
            add(
                &mut sites,
                dir.join(".agents/skills"),
                Kind::ProjectShared,
                rank,
            )?;
            add(
                &mut sites,
                dir.join(".loushang/skills"),
                Kind::ProjectPrivate,
                rank,
            )?;
        }
        input.add_user_sites(&mut sites)?;
        Ok(sites)
    }

    /// 逐根核准后复核边界并交给 Library。包须预先独立获准，计划尚未发布。
    pub fn discover(
        &self,
        library: &Library,
        packages: Vec<Package>,
        policy: Policy,
        mut check: impl FnMut(Check<'_>) -> Result<(), Stop>,
    ) -> ResultOf<Plan> {
        for (index, site) in self.sites.iter().enumerate() {
            check(Check::Read { index, site }).map_err(Error::Stopped)?;
        }
        self.verify(&mut check, &open_dir)?;
        let roots: Vec<_> = self
            .sites
            .iter()
            .map(|s| Root {
                path: &s.path,
                rank: s.rank,
                required: s.required,
            })
            .collect();
        library
            .discover(&roots, packages, policy, || check(Check::Continue))
            .map_err(Error::Discovery)
    }
}

fn add(sites: &mut Vec<Site>, path: PathBuf, kind: Kind, rank: Rank) -> ResultOf<()> {
    let index = sites.len();
    if index == MAX_ROOTS {
        return Err(Error::TooMany);
    }
    validate(&path, Field::Site(index))?;
    if let Some(first) = sites
        .iter()
        .position(|s| s.path.starts_with(&path) || path.starts_with(&s.path))
    {
        return Err(Error::Overlap(first, index));
    }
    sites.push(Site {
        path,
        kind,
        rank,
        required: matches!(kind, Kind::Temporary(_)),
    });
    Ok(())
}

impl Input<'_> {
    fn validate(&self) -> ResultOf<()> {
        validate(self.cwd, Field::Cwd)?;
        if let Some(b) = self.boundary {
            validate(b, Field::Boundary)?;
            if !self.cwd.starts_with(b) {
                return Err(Error::Boundary);
            }
        }
        validate(self.user_home, Field::UserHome)?;
        if let Some(p) = self.platform_home {
            validate(p, Field::PlatformHome)?;
        }
        self.validate_extras()
    }
    fn validate_extras(&self) -> ResultOf<()> {
        // 至少需要 cwd 双根、用户共享根与平台根。
        if self.temporary.len().saturating_add(self.resources.len()) > MAX_ROOTS - 4 {
            return Err(Error::TooMany);
        }
        for (i, path) in self.temporary.iter().enumerate() {
            validate(path, Field::Temporary(i))?;
        }
        for (i, path) in self.resources.iter().enumerate() {
            validate(path, Field::Resource(i))?;
        }
        Ok(())
    }
    fn add_user_sites(&self, sites: &mut Vec<Site>) -> ResultOf<()> {
        add(
            sites,
            self.user_home.join(".agents/skills"),
            Kind::UserShared,
            Rank::User,
        )?;
        let platform = self.platform_home.map_or_else(
            || self.user_home.join(".loushang/skills"),
            |home| home.join("skills"),
        );
        add(sites, platform, Kind::Platform, Rank::User)?;
        for (i, path) in self.resources.iter().enumerate() {
            add(sites, path.join("skills"), Kind::Configured(i), Rank::User)?;
        }
        Ok(())
    }
}

fn validate(path: &Path, field: Field) -> ResultOf<()> {
    let raw = path.as_os_str().as_bytes();
    if !path.is_absolute()
        || raw.len() > MAX_ROOT_PATH_BYTES
        || raw.contains(&0)
        || (raw != b"/"
            && raw[1..]
                .split(|c| *c == b'/')
                .any(|part| matches!(part, b"" | b"." | b"..")))
    {
        return Err(Error::Invalid(field));
    }
    Ok(())
}
