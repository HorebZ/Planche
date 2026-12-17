//! The commands the webview calls. Each one is a thin wrapper over `Core`, which holds the
//! read connection to the cache and the sync engine of the open project.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use planche_core::auth::oauth::{DeviceCode, DeviceFlow};
use planche_core::auth::{self, AuthStatus, SavedAccount};
use planche_core::cache::Cache;
use planche_core::description::Descriptions;
use planche_core::domain::{
    Board, ContentId, Issue, IssueActivity, IssueDescription, IssueLoad, ItemId, ProjectId,
    ProjectItemChoice, ProjectList, ProjectMeta, PullRequestAction, PullRequestDetail,
    PullRequestPatch, PullRequests, RepositoryIssueFilter, RepositoryIssueOptions,
    RepositoryIssueShortcut, RepositoryIssues, RepositoryIssuesLoad, RepositoryPage,
    RepositorySource, SelectedRepository, User, UserId, ViewId,
};
use planche_core::error::Error;
use planche_core::github::{GithubClient, ops};
use planche_core::intent::Intent;
use planche_core::issue::dependencies::{
    DependencyBoard, DependencyDirection, DependencyIssue, DependencyPage,
};
use planche_core::issue::labels::{CachedIssueLabels, IssueLabelCatalog, IssueLabelChange};
use planche_core::issue::priority::PrioritySource;
use planche_core::issue::publication::{Publication, PublicationChange, PublicationReceipt};
use planche_core::issue::state::IssueStatusMapping;
use planche_core::issue::sub_issues::{SubIssueCandidate, SubIssuePage};
use planche_core::issue::{self, CommentSubmission, IssueChange, IssueIntent, IssueSender};
use planche_core::repositories::Repositories;
use planche_core::sync::{
    self, SyncCommand, SyncConfig, SyncEvent, SyncHandle, SyncPrefs, SyncReport, SyncStatus,
    SystemClock,
};
use planche_core::update::{UpdateStatus, Updater};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, State};
use tauri_specta::Event;
use tokio::sync::broadcast::error::RecvError;

use crate::events;

#[derive(Debug, Clone, Serialize, Type)]
pub struct AppError {
    pub kind: ErrorKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub enum ErrorKind {
    Auth,
    Network,
    RateLimited,
    NotFound,
    GitHub,
    Cache,
    Invalid,
}

impl From<&Error> for AppError {
    fn from(error: &Error) -> Self {
        let kind = match error {
            Error::NotSignedIn
            | Error::Unauthorized
            | Error::MissingScopes(_)
            | Error::ClassicTokenRequired
            | Error::Credentials(_)
            | Error::OAuth(_) => ErrorKind::Auth,
            Error::Network(_) => ErrorKind::Network,
            Error::RateLimited { .. } => ErrorKind::RateLimited,
            Error::ProjectNotFound { .. }
            | Error::ViewNotFound(_)
            | Error::CardNotFound(_)
            | Error::NotCached { .. } => ErrorKind::NotFound,
            Error::GitHub(_) | Error::Http(_) | Error::Decode(_) => ErrorKind::GitHub,
            Error::Cache(_) => ErrorKind::Cache,
            _ => ErrorKind::Invalid,
        };

        Self {
            kind,
            message: error.to_string(),
        }
    }
}

impl From<Error> for AppError {
    fn from(error: Error) -> Self {
        Self::from(&error)
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DispatchOutcome {
    Accepted {
        #[specta(type = specta_typescript::Number)]
        seq: i64,
    },
    Rejected {
        error: AppError,
    },
}

type Result<T> = std::result::Result<T, AppError>;

pub struct Core {
    pub started: Instant,
    reader: Arc<Mutex<Cache>>,
    /// The last list from GitHub, to find the owner of a project not cached yet.
    projects: Mutex<Option<ProjectList>>,
    token: Mutex<Option<String>>,
    oauth: DeviceFlow,
    account_gate: tokio::sync::Mutex<()>,
    descriptions: Arc<Descriptions>,
    repositories: Repositories,
    issue_sender: Mutex<Option<IssueSender>>,
    updates: Arc<Updater>,
    installing: Mutex<bool>,
    engine: tokio::sync::Mutex<Option<Engine>>,
}

struct Engine {
    project: ProjectId,
    handle: SyncHandle,
}

impl Core {
    pub fn new(reader: Cache) -> Self {
        Self {
            started: Instant::now(),
            reader: Arc::new(Mutex::new(reader)),
            projects: Mutex::default(),
            token: Mutex::default(),
            oauth: DeviceFlow::default(),
            account_gate: tokio::sync::Mutex::default(),
            descriptions: Arc::default(),
            repositories: Repositories::default(),
            issue_sender: Mutex::default(),
            updates: Arc::new(Updater::new(env!("CARGO_PKG_VERSION"))),
            installing: Mutex::new(false),
            engine: tokio::sync::Mutex::default(),
        }
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, Cache> {
        self.reader.lock().expect("cache lock")
    }

    // Background commands use only the authenticated session.
    fn client(&self) -> Result<GithubClient> {
        let token = self.token.lock().expect("token lock").clone();

        Ok(GithubClient::new(token.ok_or(Error::NotSignedIn)?)?)
    }

    /// The board as displayed, or `None` before the project's first sync.
    pub fn board(&self, project: &ProjectId, view: Option<&ViewId>) -> Result<Option<Board>> {
        let cache = self.cache();
        let number = match view {
            None => None,
            Some(id) => cache
                .meta(project)?
                .and_then(|meta| meta.views.into_iter().find(|v| &v.id == id))
                .map(|v| v.number),
        };

        Ok(cache.board(project, number)?)
    }

    pub fn dispatch_intent(&self, intent: &Intent) -> DispatchOutcome {
        let installing = self.installing.lock().expect("installation gate");

        if *installing {
            return DispatchOutcome::Rejected {
                error: AppError {
                    kind: ErrorKind::Invalid,
                    message: "Planche is installing an update. Try again after restart.".into(),
                },
            };
        }

        match self.cache().enqueue(intent) {
            Ok(seq) => DispatchOutcome::Accepted { seq },
            Err(error) => DispatchOutcome::Rejected {
                error: error.into(),
            },
        }
    }

    pub fn dispatch_issue_intent(&self, account: &UserId, intent: &IssueIntent) -> DispatchOutcome {
        let installing = self.installing.lock().expect("installation gate");

        if *installing {
            return DispatchOutcome::Rejected {
                error: AppError {
                    kind: ErrorKind::Invalid,
                    message: "Planche is installing an update. Try again after restart.".into(),
                },
            };
        }

        match self
            .descriptions
            .enqueue_issue(&self.reader, account, intent)
        {
            Ok(seq) => DispatchOutcome::Accepted { seq },
            Err(error) => DispatchOutcome::Rejected {
                error: error.into(),
            },
        }
    }

    fn start_issue_sender(&self, app: &AppHandle, account: UserId) -> Result<()> {
        let installing = self.installing.lock().expect("installation gate");

        if *installing {
            return Err(AppError {
                kind: ErrorKind::Invalid,
                message: "Planche is installing an update".into(),
            });
        }

        let mut sender = self.issue_sender.lock().expect("issue sender");
        let client = self.client()?;

        self.descriptions.lock();
        self.repositories.lock();
        *sender = None;
        self.cache().reset_issue_in_flight(&account)?;
        self.descriptions.unlock(account.clone());
        self.repositories.unlock(account.clone());

        let app = app.clone();
        *sender = Some(issue::spawn(
            self.reader.clone(),
            self.descriptions.clone(),
            account,
            client,
            move |change| {
                let _ = events::IssueChanged(change).emit(&app);
            },
        ));

        Ok(())
    }

    pub fn project(&self, project: &ProjectId) -> Result<Option<ProjectMeta>> {
        Ok(self.cache().meta(project)?)
    }

    pub fn current_project(&self) -> Result<Option<ProjectId>> {
        Ok(self
            .cache()
            .get("last_project")?
            .filter(|id| !id.is_empty())
            .map(ProjectId))
    }

    /// Starts the sync engine on `project`, unless it already runs there.
    pub async fn open(&self, app: &AppHandle, project: &ProjectId) -> Result<SyncHandle> {
        let mut engine = self.engine.lock().await;

        if *self.installing.lock().expect("installation gate") {
            return Err(AppError {
                kind: ErrorKind::Invalid,
                message: "Planche is installing an update".into(),
            });
        }

        if let Some(engine) = engine.as_ref().filter(|e| &e.project == project) {
            return Ok(engine.handle.clone());
        }

        let client = self.client()?;
        let (owner, number) = match self.owner_of(project) {
            Ok(found) => found,
            // Not cached and not listed yet: the app just started on a project never synced.
            Err(_) => {
                let list = ops::list_projects(&client).await?;

                self.cache().reconcile_projects(&list)?;
                *self.projects.lock().expect("projects lock") = Some(list);

                self.owner_of(project)?
            }
        };
        let config = SyncConfig::load(&self.cache(), &owner, number)?;
        let known_organization = self.cache().meta(project)?.map(|meta| meta.owner_is_org);
        let client = client.for_owner(&owner, known_organization).await?;
        let account = self
            .cache()
            .get("account_id")?
            .map(UserId)
            .ok_or(Error::NotSignedIn)?;
        let mut cache = Cache::open_default()?;
        cache.bind_account(account);
        let handle = sync::spawn(cache, client, config, Arc::new(SystemClock));

        events::relay(app.clone(), project.clone(), handle.subscribe());
        handle.send(SyncCommand::Now).await;
        self.cache().set("last_project", project.as_str())?;
        // Dropping the previous handle stops that engine.
        *engine = Some(Engine {
            project: project.clone(),
            handle: handle.clone(),
        });

        Ok(handle)
    }

    fn owner_of(&self, project: &ProjectId) -> Result<(String, u32)> {
        if let Some(found) = self.cache().project_ref(project)? {
            return Ok(found);
        }

        let projects = self.projects.lock().expect("projects lock");

        projects
            .iter()
            .flat_map(|list| &list.owners)
            .find_map(|owner| {
                owner
                    .projects
                    .iter()
                    .find(|p| &p.id == project)
                    .map(|p| (owner.login.clone(), p.number))
            })
            .ok_or_else(|| AppError {
                kind: ErrorKind::NotFound,
                message: format!("project {project} is not in the project list"),
            })
    }

    pub async fn engine(&self) -> Option<SyncHandle> {
        self.engine.lock().await.as_ref().map(|e| e.handle.clone())
    }

    pub async fn stop(&self) {
        let mut engine = self.engine.lock().await;
        let mut sender = self.issue_sender.lock().expect("issue sender");

        *self.token.lock().expect("token lock") = None;
        self.descriptions.lock();
        self.repositories.lock();
        *sender = None;
        *engine = None;
    }
}

/// Who is signed in. With a stored token, the account the last check saw, without the network,
/// so the cached board shows at once. A revoked token surfaces as an auth error in the sync.
#[tauri::command]
#[specta::specta]
pub async fn auth_status(app: AppHandle, core: State<'_, Core>) -> Result<AuthStatus> {
    let _gate = core.account_gate.lock().await;
    let token = tauri::async_runtime::spawn_blocking(auth::load_token)
        .await
        .map_err(|_| AppError {
            kind: ErrorKind::Auth,
            message: "Could not read the saved session. Try again.".into(),
        })?;
    let token = match token {
        Ok(token) => token,
        Err(Error::NotSignedIn) => {
            core.stop().await;

            return Ok(AuthStatus::default());
        }
        Err(error) => return Err(error.into()),
    };
    let cached = auth::cached_status(&core.cache(), &token)?;

    if let Some(status) = cached {
        remember_account(&core, &status, &token).await?;
        *core.token.lock().expect("token lock") = Some(token);
        core.start_issue_sender(&app, status.id.clone().ok_or(Error::NotSignedIn)?)?;

        return Ok(status);
    }

    let status = auth::status().await?;

    remember_account(&core, &status, &token).await?;
    *core.token.lock().expect("token lock") = Some(token);
    core.start_issue_sender(&app, status.id.clone().ok_or(Error::NotSignedIn)?)?;

    Ok(status)
}

async fn remember_account(core: &Core, status: &AuthStatus, token: &str) -> Result<()> {
    let saved_token = token.to_owned();
    let saved_status = status.clone();
    tauri::async_runtime::spawn_blocking(move || {
        auth::remember_session(&saved_token, &saved_status)
    })
    .await
    .map_err(|_| Error::Unauthorized)??;
    let cache = core.cache();

    if let Some(id) = &status.id {
        cache.activate_account(id)?;
    }

    if let Some(login) = &status.login {
        cache.set("account_login", login)?;
    }

    if let Some(avatar) = &status.avatar_url {
        cache.set("account_avatar", avatar)?;
    }

    auth::remember_status(&cache, token, status)?;

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn auth_set_token(
    app: AppHandle,
    core: State<'_, Core>,
    token: String,
) -> Result<AuthStatus> {
    let _gate = core.account_gate.lock().await;
    core.oauth.cancel_all().await;
    let status = auth::set_token(&token).await?;

    core.stop().await;
    accept_account(&app, &core, &status).await?;

    Ok(status)
}

async fn accept_account(app: &AppHandle, core: &Core, status: &AuthStatus) -> Result<()> {
    let token = auth::load_token()?;

    core.descriptions.lock();
    core.repositories.lock();
    *core.projects.lock().expect("projects lock") = None;
    remember_account(core, status, &token).await?;
    *core.token.lock().expect("token lock") = Some(token);
    core.start_issue_sender(app, status.id.clone().ok_or(Error::NotSignedIn)?)?;

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn auth_accounts() -> Result<Vec<SavedAccount>> {
    Ok(auth::accounts())
}

#[tauri::command]
#[specta::specta]
pub async fn auth_switch_account(
    app: AppHandle,
    core: State<'_, Core>,
    id: UserId,
) -> Result<AuthStatus> {
    let _gate = core.account_gate.lock().await;
    core.oauth.cancel_all().await;
    let status = tauri::async_runtime::spawn_blocking(move || auth::switch_account(&id))
        .await
        .map_err(|_| Error::Unauthorized)??;

    core.stop().await;
    accept_account(&app, &core, &status).await?;

    Ok(status)
}

#[tauri::command]
#[specta::specta]
pub async fn auth_oauth_start(core: State<'_, Core>) -> Result<DeviceCode> {
    Ok(core.oauth.start().await?)
}

#[tauri::command]
#[specta::specta]
pub async fn auth_organizations_start(core: State<'_, Core>) -> Result<DeviceCode> {
    Ok(core.oauth.start_organizations().await?)
}

#[tauri::command]
#[specta::specta]
pub async fn auth_oauth_poll(
    app: AppHandle,
    core: State<'_, Core>,
    user_code: String,
) -> Result<Option<AuthStatus>> {
    let _gate = core.account_gate.lock().await;
    let status = core.oauth.poll(&user_code).await?;

    if let Some(status) = &status {
        core.stop().await;
        accept_account(&app, &core, status).await?;
    }

    Ok(status)
}

#[tauri::command]
#[specta::specta]
pub async fn auth_oauth_cancel(core: State<'_, Core>, user_code: String) -> Result<()> {
    core.oauth.cancel(&user_code).await;

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn auth_oauth_copy_code(core: State<'_, Core>, user_code: String) -> Result<()> {
    Ok(core.oauth.copy_code(&user_code).await?)
}

#[tauri::command]
#[specta::specta]
pub async fn copy_to_clipboard(text: String) -> Result<()> {
    let unavailable = || AppError {
        kind: ErrorKind::Invalid,
        message: "Could not access the system clipboard.".into(),
    };

    tauri::async_runtime::spawn_blocking(move || planche_core::copy_to_clipboard(&text))
        .await
        .map_err(|_| unavailable())?
        .map_err(|_| unavailable())
}

#[tauri::command]
#[specta::specta]
pub async fn auth_sign_out(core: State<'_, Core>) -> Result<()> {
    let _gate = core.account_gate.lock().await;
    core.oauth.cancel_all().await;
    core.stop().await;
    tauri::async_runtime::spawn_blocking(auth::sign_out)
        .await
        .map_err(|_| AppError {
            kind: ErrorKind::Auth,
            message: "Could not remove the saved session. Try again.".into(),
        })??;

    Ok(())
}

/// GitHub's list, or the cached projects when GitHub is unreachable.
#[tauri::command]
#[specta::specta]
pub async fn list_projects(core: State<'_, Core>) -> Result<ProjectList> {
    let token = core.token.lock().expect("token lock").clone();
    let client = core.client()?;

    match ops::list_projects(&client).await {
        Ok(list) => {
            let current_token = core.token.lock().expect("token lock");

            if *current_token != token {
                return Err(Error::NotSignedIn.into());
            }

            core.cache().reconcile_projects(&list)?;
            *core.projects.lock().expect("projects lock") = Some(list.clone());

            Ok(list)
        }
        Err(Error::Network(_)) => Ok(core.cache().account_projects()?),
        Err(error) => Err(error.into()),
    }
}

/// The projects in the cache, at once, while `list_projects` asks GitHub.
#[tauri::command]
#[specta::specta]
pub async fn cached_projects(core: State<'_, Core>) -> Result<ProjectList> {
    Ok(core.cache().account_projects()?)
}

#[tauri::command]
#[specta::specta]
pub fn cached_repositories(
    core: State<'_, Core>,
    account: UserId,
) -> Result<Vec<SelectedRepository>> {
    Ok(core.repositories.cached(&core.reader, &account)?)
}

#[tauri::command]
#[specta::specta]
pub async fn repository_catalog(
    core: State<'_, Core>,
    account: UserId,
    source: RepositorySource,
    search: String,
    after: Option<String>,
) -> Result<RepositoryPage> {
    let client = core.client()?;

    Ok(core
        .repositories
        .catalog(
            &account,
            ops::repository_catalog(&client, &account, source, &search, after),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn select_repository(
    core: State<'_, Core>,
    account: UserId,
    reference: String,
) -> Result<Vec<SelectedRepository>> {
    if *core.installing.lock().expect("installation gate") {
        return Err(AppError {
            kind: ErrorKind::Invalid,
            message: "Planche is installing an update".into(),
        });
    }

    let client = core.client()?;

    Ok(core
        .repositories
        .select(
            &core.reader,
            &account,
            ops::repository_by_reference(&client, &account, &reference),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub fn remove_repository(
    core: State<'_, Core>,
    account: UserId,
    id: String,
) -> Result<Vec<SelectedRepository>> {
    let installing = core.installing.lock().expect("installation gate");
    if *installing {
        return Err(AppError {
            kind: ErrorKind::Invalid,
            message: "Planche is installing an update".into(),
        });
    }

    Ok(core.repositories.remove(&core.reader, &account, &id)?)
}

#[tauri::command]
#[specta::specta]
pub async fn refresh_repository(
    core: State<'_, Core>,
    account: UserId,
    id: String,
) -> Result<Option<SelectedRepository>> {
    let selected = core
        .repositories
        .cached(&core.reader, &account)?
        .into_iter()
        .find(|selected| selected.repository.id == id);
    let Some(selected) = selected else {
        return Ok(None);
    };
    let client = core.client()?;

    Ok(core
        .repositories
        .refresh(
            &core.reader,
            &account,
            &id,
            ops::repository_by_id(&client, &account, &selected.repository),
        )
        .await?)
}

/// Makes `project_id` the open project: its engine syncs it, and the app reopens it next time.
#[tauri::command]
#[specta::specta]
pub async fn open_project(
    app: AppHandle,
    core: State<'_, Core>,
    project_id: ProjectId,
) -> Result<()> {
    core.open(&app, &project_id).await.map(|_| ())
}

/// The project the app opened last.
#[tauri::command]
#[specta::specta]
pub async fn current_project(core: State<'_, Core>) -> Result<Option<ProjectId>> {
    core.current_project()
}

/// The cached metadata, or `None` before the first sync.
#[tauri::command]
#[specta::specta]
pub async fn get_project(
    core: State<'_, Core>,
    project_id: ProjectId,
) -> Result<Option<ProjectMeta>> {
    core.project(&project_id)
}

/// The board from the cache, or `None` before the first sync.
#[tauri::command]
#[specta::specta]
pub async fn get_board(
    core: State<'_, Core>,
    project_id: ProjectId,
    view_id: Option<ViewId>,
) -> Result<Option<Board>> {
    core.board(&project_id, view_id.as_ref())
}

#[tauri::command]
#[specta::specta]
pub async fn cached_issue_description(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<Option<IssueDescription>> {
    Ok(core.descriptions.cached(&core.reader, &account, &content)?)
}

#[tauri::command]
#[specta::specta]
pub async fn refresh_issue_description(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<Option<IssueDescription>> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .refresh(
            &core.reader,
            &account,
            &content,
            ops::issue_description(&client, &account, &content),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn resolve_issue(
    core: State<'_, Core>,
    account: UserId,
    url: String,
) -> Result<Option<ContentId>> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .resolve_issue(&account, ops::issue_reference(&client, &account, &url))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn cached_issue(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<Option<Issue>> {
    Ok(core
        .descriptions
        .cached_issue(&core.reader, &account, &content)?)
}

#[tauri::command]
#[specta::specta]
pub fn cached_issue_comments(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<Vec<CommentSubmission>> {
    Ok(core
        .descriptions
        .comments(&core.reader, &account, &content)?)
}

#[tauri::command]
#[specta::specta]
pub async fn cached_issue_activity(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<Option<IssueActivity>> {
    Ok(core
        .descriptions
        .cached_activity(&core.reader, &account, &content)?)
}

#[tauri::command]
#[specta::specta]
pub async fn refresh_issue_activity(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<Option<IssueActivity>> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .refresh_activity(
            &core.reader,
            &account,
            &content,
            ops::issue_activity(&client, &account, &content),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn refresh_issue(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<IssueLoad> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .refresh_issue(
            &core.reader,
            &account,
            &content,
            ops::issue(&client, &account, &content),
        )
        .await?)
}

/// Accepted confirms the local enqueue commit, not synchronization with GitHub.
#[tauri::command]
#[specta::specta]
pub async fn dispatch_intent(
    core: State<'_, Core>,
    account: UserId,
    intent: Intent,
) -> Result<DispatchOutcome> {
    let _gate = core.account_gate.lock().await;
    core.client()?;
    if core.cache().get("account_id")?.as_deref() != Some(account.as_str()) {
        return Err(Error::NotSignedIn.into());
    }
    let outcome = core.dispatch_intent(&intent);

    if matches!(outcome, DispatchOutcome::Accepted { .. })
        && let Some(engine) = core.engine().await
    {
        engine.send(SyncCommand::Flush).await;
    }

    Ok(outcome)
}

#[tauri::command]
#[specta::specta]
pub fn dispatch_issue_intent(
    app: AppHandle,
    core: State<'_, Core>,
    account: UserId,
    intent: IssueIntent,
) -> Result<DispatchOutcome> {
    let outcome = core.dispatch_issue_intent(&account, &intent);

    if matches!(outcome, DispatchOutcome::Accepted { .. }) {
        if let Some(sender) = core.issue_sender.lock().expect("issue sender").as_ref() {
            sender.wake();
        }

        let _ = events::IssueChanged(IssueChange {
            dependencies_changed: false,
            labels: None,
            state_changed: false,
            account,
            content: intent.content_id().clone(),
            error: None,
            sub_issues_changed: false,
            deleted: None,
        })
        .emit(&app);
    }

    Ok(outcome)
}

#[tauri::command]
#[specta::specta]
pub async fn get_dependency_board(
    core: State<'_, Core>,
    account: UserId,
    ids: Vec<ContentId>,
) -> Result<DependencyBoard> {
    let client = core.client()?;
    Ok(core
        .descriptions
        .read_for_account(&account, ops::dependency_board(&client, &account, ids))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn get_issue_dependencies(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
    direction: DependencyDirection,
    after: Option<String>,
) -> Result<DependencyPage> {
    let client = core.client()?;
    Ok(core
        .descriptions
        .read_for_account(
            &account,
            ops::dependency_page(&client, &account, &content, direction, after.as_deref()),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn find_issue_dependencies(
    core: State<'_, Core>,
    account: UserId,
    repository: Option<String>,
    query: String,
) -> Result<Vec<DependencyIssue>> {
    let client = core.client()?;
    Ok(core
        .descriptions
        .read_for_account(
            &account,
            ops::find_dependencies(&client, &account, repository.as_deref(), &query),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn issue_dependency_pending(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<bool> {
    Ok(core
        .descriptions
        .read_for_account(&account, async {
            core.cache().dependency_pending(&account, &content)
        })
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn get_sub_issues(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
    after: Option<String>,
) -> Result<SubIssuePage> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .read_for_account(
            &account,
            ops::sub_issues(&client, &account, &content, after.as_deref()),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn find_project_items(
    core: State<'_, Core>,
    account: UserId,
    repository: Option<String>,
    query: String,
) -> Result<Vec<ProjectItemChoice>> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .read_for_account(
            &account,
            ops::find_project_items(&client, &account, repository.as_deref(), &query),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn pull_requests(core: State<'_, Core>, account: UserId) -> Result<PullRequests> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .read_for_account(&account, ops::pull_requests(&client, &account))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn pull_request_detail(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<Option<PullRequestDetail>> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .read_for_account(
            &account,
            ops::pull_request_detail(&client, &account, &content),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn pull_request_action(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
    action: PullRequestAction,
) -> Result<()> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .read_for_account(
            &account,
            ops::pull_request_action(&client, &content, &action),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn pull_request_patches(
    core: State<'_, Core>,
    account: UserId,
    repository: String,
    number: u32,
) -> Result<Vec<PullRequestPatch>> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .read_for_account(
            &account,
            ops::pull_request_patches(&client, &repository, number),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn resolve_sub_issue_candidate(
    core: State<'_, Core>,
    account: UserId,
    url: String,
) -> Result<SubIssueCandidate> {
    let client = core.client()?;

    Ok(core
        .descriptions
        .read_for_account(&account, ops::sub_issue_candidate(&client, &account, &url))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn sub_issue_change_pending(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<bool> {
    Ok(core
        .descriptions
        .read_for_account(&account, async {
            core.cache().sub_issue_change_pending(&account, &content)
        })
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn project_issue_priority(
    core: State<'_, Core>,
    account: UserId,
    project: ProjectId,
    item: ItemId,
) -> Result<Option<PrioritySource>> {
    Ok(core
        .descriptions
        .read_for_account(&account, async {
            core.cache().project_priority(&project, &item)
        })
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn organization_issue_priority(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<Option<PrioritySource>> {
    let client = core.client()?;
    Ok(core
        .descriptions
        .read_for_account(&account, async {
            let source = ops::organization_priority(&client, &account, &content).await?;
            source
                .map(|source| {
                    core.cache()
                        .overlay_organization_priority(&account, &content, source)
                })
                .transpose()
        })
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn issue_status_mappings(
    core: State<'_, Core>,
    account: UserId,
    project: ProjectId,
    change: Option<Vec<IssueStatusMapping>>,
) -> Result<Vec<IssueStatusMapping>> {
    Ok(core
        .descriptions
        .read_for_account(&account, async {
            core.cache()
                .issue_status_mappings(&account, &project, change)
        })
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn issue_state_pending(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<bool> {
    Ok(core
        .descriptions
        .read_for_account(&account, async {
            core.cache().issue_state_pending(&account, &content)
        })
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn cached_issue_labels(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<CachedIssueLabels> {
    Ok(core
        .descriptions
        .read_for_account(&account, async {
            core.cache().cached_issue_labels(&account, &content)
        })
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn refresh_issue_label_catalog(
    app: AppHandle,
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<IssueLabelCatalog> {
    let client = core.client()?;
    let result = core
        .descriptions
        .refresh_issue_label_catalog(
            &core.reader,
            &account,
            &content,
            ops::issue_labels(&client, &account, &content, true),
        )
        .await?;

    let labels = match result {
        IssueLabelCatalog::Ready { .. } => None,
        IssueLabelCatalog::ReadOnly => Some(IssueLabelChange::ReadOnly),
        IssueLabelCatalog::Unavailable => Some(IssueLabelChange::Unavailable),
    };
    if labels.is_some() {
        let _ = events::IssueChanged(IssueChange {
            dependencies_changed: false,
            labels,
            account,
            content,
            error: None,
            state_changed: false,
            sub_issues_changed: false,
            deleted: None,
        })
        .emit(&app);
    }
    Ok(result)
}

#[tauri::command]
#[specta::specta]
pub async fn issue_deletion_pending(
    core: State<'_, Core>,
    account: UserId,
    content: ContentId,
) -> Result<bool> {
    Ok(core
        .descriptions
        .read_for_account(&account, async {
            core.cache().issue_deletion_pending(&account, &content)
        })
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn issue_publication(
    core: State<'_, Core>,
    account: UserId,
    key: String,
    change: Option<PublicationChange>,
) -> Result<Option<PublicationReceipt>> {
    let _account = core.account_gate.lock().await;
    let installing = core.installing.lock().expect("installation gate");
    if core.token.lock().expect("token lock").is_none() {
        return Err(Error::NotSignedIn.into());
    }

    let mut cache = core.cache();
    if cache.get("account_id")?.as_deref() != Some(account.as_str()) {
        return Err(Error::NotSignedIn.into());
    }
    if key.is_empty()
        || key.len() > 256
        || !key.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'-' | b'_' | b'=' | b'+' | b'/')
        })
    {
        return Err(Error::InvalidDraft("Invalid publication key.".into()).into());
    }
    let id = ContentId(format!("issue-publication:{key}"));

    let wake = matches!(
        &change,
        Some(PublicationChange::Submit { .. } | PublicationChange::Add { .. })
    );
    if let Some(change) = change {
        if *installing {
            return Err(AppError {
                kind: ErrorKind::Invalid,
                message: "Planche is installing an update".into(),
            });
        }
        match change {
            PublicationChange::Submit { action } => {
                if let Publication::Convert { item_id, .. } = &action
                    && key != format!("convert:{item_id}")
                {
                    return Err(Error::InvalidDraft("Invalid draft conversion key.".into()).into());
                }
                if let Publication::Create {
                    parent_id: Some(parent),
                    ..
                } = &action
                    && (parent.as_str().is_empty() || key != format!("child:{parent}"))
                {
                    return Err(Error::SubIssue("Invalid sub-issue publication key.".into()).into());
                }
                cache.enqueue_publication(&account, &id, &action)?;
            }
            PublicationChange::Add { project_id } => {
                cache.add_publication(&account, &id, &project_id)?;
            }
            PublicationChange::Clear => cache.clear_publication(&account, &id)?,
        }
    }

    let receipt = cache.publication(&account, &id)?;
    drop(cache);

    if wake
        && receipt
            .as_ref()
            .is_some_and(|receipt| receipt.outcome.is_none())
        && let Some(sender) = core.issue_sender.lock().expect("issue sender").as_ref()
    {
        sender.wake();
    }

    Ok(receipt)
}

/// Who can be assigned in `repo`, an `owner/name`.
#[tauri::command]
#[specta::specta]
pub async fn list_assignable_users(core: State<'_, Core>, repo: String) -> Result<Vec<User>> {
    let (owner, name) = repo.split_once('/').ok_or_else(|| AppError {
        kind: ErrorKind::Invalid,
        message: format!("expected owner/name, got `{repo}`"),
    })?;
    let client = core.client()?;

    Ok(ops::assignable_users(&client, owner, name).await?)
}

/// Syncs now and waits for the result.
#[tauri::command]
#[specta::specta]
pub async fn refresh_project(
    app: AppHandle,
    core: State<'_, Core>,
    project_id: ProjectId,
) -> Result<SyncReport> {
    let engine = core.open(&app, &project_id).await?;
    let mut events = engine.subscribe();

    engine.send(SyncCommand::Now).await;

    loop {
        match events.recv().await {
            Ok(SyncEvent::Synced { report, .. }) => return Ok(report),
            Ok(SyncEvent::SyncFailed { error, .. }) => return Err(error.as_ref().into()),
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => {
                return Err(AppError {
                    kind: ErrorKind::Invalid,
                    message: "the sync engine stopped".into(),
                });
            }
        }
    }
}

#[tauri::command]
#[specta::specta]
pub async fn sync_status(core: State<'_, Core>) -> Result<SyncStatus> {
    Ok(core
        .engine()
        .await
        .map(|engine| engine.status())
        .unwrap_or_default())
}

#[tauri::command]
#[specta::specta]
pub async fn get_sync_prefs(core: State<'_, Core>) -> Result<SyncPrefs> {
    Ok(SyncPrefs::load(&core.cache())?)
}

#[tauri::command]
#[specta::specta]
pub async fn set_sync_prefs(core: State<'_, Core>, prefs: SyncPrefs) -> Result<SyncPrefs> {
    prefs.save(&core.cache())?;

    if let Some(engine) = core.engine().await {
        engine.send(SyncCommand::Configure(prefs)).await;
    }

    Ok(prefs)
}

#[tauri::command]
#[specta::specta]
pub async fn check_updates(app: AppHandle, core: State<'_, Core>) -> Result<UpdateStatus> {
    Ok(core
        .updates
        .check(|status| {
            let _ = events::UpdateChanged(status).emit(&app);
        })
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn download_update(app: AppHandle, core: State<'_, Core>) -> Result<UpdateStatus> {
    Ok(core
        .updates
        .download(|status| {
            let _ = events::UpdateChanged(status).emit(&app);
        })
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn open_update_download(core: State<'_, Core>) -> Result<()> {
    let updater = core.updates.clone();

    tauri::async_runtime::spawn_blocking(move || updater.open_download())
        .await
        .map_err(|_| AppError {
            kind: ErrorKind::Invalid,
            message: "Could not open the update download folder".into(),
        })?
        .map_err(AppError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn install_update(app: AppHandle, core: State<'_, Core>) -> Result<()> {
    if core.updates.status().kind != planche_core::update::UpdateKind::Automatic {
        return Err(AppError {
            kind: ErrorKind::Invalid,
            message: "Close Planche and install the verified download manually".into(),
        });
    }

    {
        let mut installing = core.installing.lock().expect("installation gate");

        if *installing {
            return Err(AppError {
                kind: ErrorKind::Invalid,
                message: "An update is already being installed".into(),
            });
        }

        *installing = true;
    }

    let previous = core.engine.lock().await.take();

    if let Some(engine) = &previous {
        engine.handle.shutdown().await;
    }

    let sender = core.issue_sender.lock().expect("issue sender").take();

    if let Some(sender) = sender {
        sender.shutdown().await;
    }

    core.descriptions.lock();
    core.repositories.lock();
    drop(core.cache());
    let updater = core.updates.clone();
    let progress = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        updater.install(|status| {
            let _ = events::UpdateChanged(status).emit(&progress);
        })
    })
    .await
    .map_err(|_| AppError {
        kind: ErrorKind::Invalid,
        message: "The update installer stopped unexpectedly".into(),
    })
    .and_then(|result| result.map_err(AppError::from));

    if let Err(error) = result {
        *core.installing.lock().expect("installation gate") = false;

        if core.token.lock().expect("token lock").is_some()
            && let Some(account) = core.cache().get("account_id")?
        {
            core.start_issue_sender(&app, UserId(account))?;
        }

        if let Some(engine) = previous {
            let _ = core.open(&app, &engine.project).await;
        }

        return Err(error);
    }

    app.restart();
}

/// Logs a webview timing next to the time since `setup`, for the perf budget.
#[tauri::command]
#[specta::specta]
pub fn perf_mark(core: State<'_, Core>, name: String, ms: f64) {
    println!(
        "perf {name} since_setup={}ms webview={ms:.0}ms",
        core.started.elapsed().as_millis()
    );
}

#[cfg(test)]
#[path = "commands.test.rs"]
mod tests;

#[tauri::command]
#[specta::specta]
pub fn cached_repository_issues(
    core: State<'_, Core>,
    account: UserId,
    id: String,
    filter: RepositoryIssueFilter,
) -> Result<Option<RepositoryIssues>> {
    Ok(core
        .repositories
        .read_repository(&core.reader, &account, &id, |cache| {
            cache.repository_issues(&account, &id, &filter)
        })?)
}

#[tauri::command]
#[specta::specta]
pub async fn refresh_repository_issues(
    core: State<'_, Core>,
    account: UserId,
    id: String,
    filter: RepositoryIssueFilter,
    after: Option<String>,
) -> Result<RepositoryIssuesLoad> {
    let client = core.client()?;
    Ok(core
        .repositories
        .refresh_issues(
            &core.reader,
            &account,
            &id,
            &filter,
            after.as_deref(),
            ops::repository_issues(&client, &account, &id, &filter, after.as_deref()),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub fn cached_repository_issue_options(
    core: State<'_, Core>,
    account: UserId,
    id: String,
) -> Result<Option<RepositoryIssueOptions>> {
    Ok(core
        .repositories
        .read_repository(&core.reader, &account, &id, |cache| {
            cache.repository_issue_options(&account, &id)
        })?)
}

#[tauri::command]
#[specta::specta]
pub async fn refresh_repository_issue_options(
    core: State<'_, Core>,
    account: UserId,
    id: String,
) -> Result<Option<RepositoryIssueOptions>> {
    let client = core.client()?;
    Ok(core
        .repositories
        .refresh_issue_options(
            &core.reader,
            &account,
            &id,
            ops::repository_issue_options(&client, &account, &id),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub fn repository_issue_shortcuts(
    core: State<'_, Core>,
    account: UserId,
    id: String,
) -> Result<Vec<RepositoryIssueShortcut>> {
    Ok(core
        .repositories
        .read_repository(&core.reader, &account, &id, |cache| {
            cache.repository_issue_shortcuts(&account, &id)
        })?)
}

#[tauri::command]
#[specta::specta]
pub fn save_repository_issue_shortcut(
    core: State<'_, Core>,
    account: UserId,
    id: String,
    filter: RepositoryIssueFilter,
) -> Result<Vec<RepositoryIssueShortcut>> {
    let installing = core.installing.lock().expect("installation gate");
    if *installing {
        return Err(AppError {
            kind: ErrorKind::Invalid,
            message: "Planche is installing an update".into(),
        });
    }
    Ok(core
        .repositories
        .read_repository(&core.reader, &account, &id, |cache| {
            cache.save_repository_issue_shortcut(&account, &id, &filter)
        })?)
}

#[tauri::command]
#[specta::specta]
pub fn rename_repository_issue_shortcut(
    core: State<'_, Core>,
    account: UserId,
    id: String,
    shortcut: String,
    name: String,
) -> Result<Vec<RepositoryIssueShortcut>> {
    let installing = core.installing.lock().expect("installation gate");
    if *installing {
        return Err(AppError {
            kind: ErrorKind::Invalid,
            message: "Planche is installing an update".into(),
        });
    }
    Ok(core
        .repositories
        .read_repository(&core.reader, &account, &id, |cache| {
            cache.rename_repository_issue_shortcut(&account, &id, &shortcut, &name)
        })?)
}

#[tauri::command]
#[specta::specta]
pub fn delete_repository_issue_shortcut(
    core: State<'_, Core>,
    account: UserId,
    id: String,
    shortcut: String,
) -> Result<Vec<RepositoryIssueShortcut>> {
    let installing = core.installing.lock().expect("installation gate");
    if *installing {
        return Err(AppError {
            kind: ErrorKind::Invalid,
            message: "Planche is installing an update".into(),
        });
    }
    Ok(core
        .repositories
        .read_repository(&core.reader, &account, &id, |cache| {
            cache.delete_repository_issue_shortcut(&account, &id, &shortcut)
        })?)
}
