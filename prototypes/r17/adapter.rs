// 仅装入独立 Hosting 副本，复用其已有的可选命令与受管绑定。
impl WorkspaceRoots {
    pub fn workspace_files(&self, grants: Vec<Grant>) -> Result<Workspace, Error> {
        Workspace::open_bound(self.project_path()?, grants, None, Some(self.clone()))
    }
}
