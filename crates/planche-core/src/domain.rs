use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RepositorySummary {
    pub id: String,
    pub full_name: String,
    pub url: String,
    pub owner_is_org: bool,
    pub has_issues: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct SelectedRepository {
    pub repository: RepositorySummary,
    pub unavailable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct RepositoryPage {
    pub repositories: Vec<RepositorySummary>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RepositorySource {
    Personal,
    Organizations,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RepositoryIssueState {
    Open,
    Closed,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RepositoryIssueFilter {
    pub state: RepositoryIssueState,
    pub milestone: Option<u32>,
    pub labels: Vec<String>,
}

impl RepositoryIssueFilter {
    pub fn normalized(&self) -> Self {
        let mut filter = self.clone();
        filter.labels.sort();
        filter.labels.dedup();
        filter
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RepositoryIssues {
    pub issues: Vec<ItemContent>,
    #[serde(default)]
    pub columns: Vec<RepositoryIssueColumn>,
    pub next_cursor: Option<String>,
    pub complete: bool,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RepositoryIssueStatus {
    Backlog,
    Ready,
    InProgress,
    Review,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RepositoryIssueColumn {
    pub status: RepositoryIssueStatus,
    pub items: Vec<ContentId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RepositoryIssuesLoad {
    Ready { data: RepositoryIssues },
    Offline { data: Option<RepositoryIssues> },
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RepositoryMilestone {
    pub number: u32,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RepositoryIssueOptions {
    pub labels: Vec<Label>,
    pub milestones: Vec<RepositoryMilestone>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RepositoryIssueShortcut {
    pub id: String,
    pub name: String,
    pub filter: RepositoryIssueFilter,
}

macro_rules! id_type {
    ($($(#[$doc:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<String> for $name {
            fn from(id: String) -> Self {
                Self(id)
            }
        }
    )+};
}

id_type! {
    /// Node ID of a `ProjectV2`.
    ProjectId,
    /// Node ID of a `ProjectV2Item`, the card. Not the ID of its issue or pull request.
    ItemId,
    /// Node ID of a project field such as Status.
    FieldId,
    /// ID of a single-select option. GitHub types it `String`, not `ID`.
    OptionId,
    /// Node ID of a `ProjectV2View`.
    ViewId,
    /// Node ID of a `User`.
    UserId,
    /// Node ID of the item content, an `Issue`, `PullRequest` or `DraftIssue`.
    ContentId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct Viewer {
    pub id: UserId,
    pub login: String,
    pub name: Option<String>,
    pub avatar_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct User {
    pub id: UserId,
    pub login: String,
    pub avatar_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Label {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    /// Hex color without `#`, as GitHub sends it.
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct IssueDescription {
    pub body: String,
    pub fetched_at: String,
    pub pending: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct IssueActivity {
    pub entries: Vec<ActivityEntry>,
    pub pull_requests: Vec<ClosingPullRequest>,
    pub fetched_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ActivityEntry {
    pub id: String,
    pub kind: ActivityKind,
    pub author: Option<String>,
    pub created_at: String,
    pub body: Option<String>,
    pub subject: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    Created,
    Comment,
    CommentDeleted,
    Closed,
    Reopened,
    Assigned,
    Unassigned,
    Labeled,
    Unlabeled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ClosingPullRequest {
    pub id: String,
    pub repo: String,
    pub number: u32,
    pub title: String,
    pub url: String,
    pub state: PullRequestState,
    pub is_draft: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct IssuePermissions {
    #[serde(default)]
    pub comment: bool,
    pub assign: bool,
    pub close: bool,
    pub reopen: bool,
    pub label: bool,
    pub update: bool,
    pub delete: bool,
}

/// Shared GitHub content, without a Project's fields, position or item ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Issue {
    pub content: ItemContent,
    /// Project summaries can contain only the first page of labels or assignees.
    pub complete: bool,
    /// Unknown until the issue itself has been fetched; Project access grants no issue rights.
    pub permissions: Option<IssuePermissions>,
    pub fetched_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum IssueLoad {
    Ready {
        issue: Issue,
    },
    Offline {
        issue: Option<Issue>,
    },
    /// GitHub does not distinguish a deleted issue from one the token cannot see.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ProjectList {
    /// The viewer first, then organizations by login.
    pub owners: Vec<OwnerProjects>,
    /// Organizations that refused the token, usually SAML SSO without authorization.
    pub sso_blocked: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct OwnerProjects {
    pub login: String,
    pub is_org: bool,
    pub projects: Vec<ProjectSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ProjectSummary {
    pub id: ProjectId,
    pub number: u32,
    pub title: String,
    pub closed: bool,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ProjectMeta {
    pub id: ProjectId,
    pub number: u32,
    pub title: String,
    pub url: String,
    pub owner: String,
    pub owner_is_org: bool,
    pub can_update: bool,
    pub updated_at: String,
    pub fields: Vec<Field>,
    pub views: Vec<View>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct Field {
    #[serde(default)]
    pub is_issue_field: Option<bool>,
    pub id: FieldId,
    pub name: String,
    /// GitHub's `ProjectV2FieldType`, such as `SINGLE_SELECT` or `TITLE`.
    pub data_type: String,
    /// `Some` only for single-select fields.
    pub options: Option<Vec<SelectOption>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct SelectOption {
    pub id: OptionId,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub enum ViewLayout {
    Board,
    Table,
    Roadmap,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct View {
    pub id: ViewId,
    pub number: u32,
    pub name: String,
    pub layout: ViewLayout,
    /// Ignored in v1: the board shows every unarchived item.
    pub filter: Option<String>,
    /// False when the view sorts by a field, so a card cannot be reordered by hand.
    pub manual_order: bool,
    /// The field a board view uses for its columns.
    pub group_by: Option<FieldId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: ItemId,
    pub archived: bool,
    pub updated_at: String,
    pub single_selects: Vec<(FieldId, OptionId)>,
    pub content: ItemContent,
}

impl Item {
    pub fn option_for(&self, field: &FieldId) -> Option<&OptionId> {
        self.single_selects
            .iter()
            .find(|(f, _)| f == field)
            .map(|(_, o)| o)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum IssueState {
    Open,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum PullRequestState {
    Open,
    Closed,
    Merged,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct CardDetails {
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub author: Option<Author>,
    pub comment_count: Option<u32>,
    pub parent_title: Option<String>,
    pub sub_issues: Option<SubIssues>,
    pub blocked_by: u32,
    pub blocking: u32,
    pub pull_request_count: u32,
    pub has_draft_pull_request: bool,
    /// The linked PR when there is exactly one; otherwise the count is displayed.
    pub pull_request: Option<LinkedPullRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Author {
    pub login: String,
    pub avatar_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct SubIssues {
    pub completed: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct LinkedPullRequest {
    pub number: u32,
    pub title: String,
    pub state: PullRequestState,
    pub is_draft: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemContent {
    Draft {
        id: ContentId,
        title: String,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        edit_error: Option<String>,
        assignees: Vec<User>,
    },
    Issue {
        id: ContentId,
        number: u32,
        title: String,
        url: String,
        repo: String,
        state: IssueState,
        assignees: Vec<User>,
        labels: Vec<Label>,
        #[serde(default)]
        details: Box<CardDetails>,
    },
    PullRequest {
        id: ContentId,
        number: u32,
        title: String,
        url: String,
        repo: String,
        state: PullRequestState,
        is_draft: bool,
        assignees: Vec<User>,
        labels: Vec<Label>,
        #[serde(default)]
        details: Box<CardDetails>,
    },
    /// Content the token cannot read, such as an issue from a private repo.
    Redacted,
}

impl ItemContent {
    pub fn title(&self) -> &str {
        match self {
            Self::Draft { title, .. }
            | Self::Issue { title, .. }
            | Self::PullRequest { title, .. } => title,
            Self::Redacted => "Redacted item",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ProjectItemKind {
    Issue,
    PullRequest,
}

/// The pull requests that involve the viewer, in the groups of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PullRequests {
    /// A review is requested from the viewer by name.
    pub review: PullRequestGroup,
    /// A review is requested from a team of the viewer.
    pub team_review: PullRequestGroup,
    /// Open, reviewed by the viewer without approval, and no longer awaiting the viewer.
    pub reviewing: PullRequestGroup,
    /// Approved by the viewer, or closed after the viewer's review, in the last 30 days.
    pub done: PullRequestGroup,
    /// Open and ready for review, by the viewer.
    pub open: PullRequestGroup,
    pub draft: PullRequestGroup,
    /// Merged in the last 30 days.
    pub merged: PullRequestGroup,
    /// Closed without merge in the last 30 days.
    pub closed: PullRequestGroup,
}

/// The first page of a group, and how many pull requests GitHub counts in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PullRequestGroup {
    pub total: u32,
    pub entries: Vec<PullRequestEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PullRequestEntry {
    pub id: ContentId,
    pub repository: String,
    pub number: u32,
    pub title: String,
    pub url: String,
    pub body: String,
    pub author: Option<Author>,
    pub state: PullRequestState,
    pub is_draft: bool,
    pub updated_at: String,
    pub additions: u32,
    pub deletions: u32,
    pub changed_files: u32,
    pub base: String,
    pub head: String,
    pub review_decision: Option<ReviewDecision>,
    pub labels: Vec<Label>,
    pub reviews: Vec<PullRequestReview>,
    /// The checks of the last commit, when GitHub reports any.
    pub checks: Option<CheckState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecision {
    Approved,
    ChangesRequested,
    ReviewRequired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PullRequestReview {
    pub author: Author,
    pub decision: ReviewDecision,
}

/// What the detail pane loads for one pull request. A section GitHub refuses stays empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PullRequestDetail {
    pub id: ContentId,
    pub state: PullRequestState,
    /// The viewer wrote the pull request, so GitHub refuses a review decision from them.
    pub own: bool,
    /// The head commit this detail describes. A merge names it, so GitHub refuses a later push.
    pub head: String,
    pub can_merge: bool,
    pub merge_method: MergeMethod,
    pub can_close: bool,
    pub can_reopen: bool,
    /// The viewer has review comments that wait for a submitted review.
    pub pending_review: bool,
    /// The last 100 events.
    pub timeline: Vec<PullRequestEvent>,
    /// The first 100 review threads.
    pub threads: Vec<ReviewThread>,
    pub reviewers: Vec<PullRequestReviewer>,
    pub checks: Option<PullRequestChecks>,
    pub branch: Option<BranchState>,
    /// The first 100 files.
    pub files: Vec<PullRequestFile>,
    pub file_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PullRequestReviewer {
    pub name: String,
    pub avatar_url: Option<String>,
    pub kind: ReviewerKind,
    pub state: ReviewerState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ReviewerKind {
    User,
    Team,
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ReviewerState {
    /// Requested, with no review since the request.
    Pending,
    Approved,
    ChangesRequested,
    Commented,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PullRequestChecks {
    pub state: CheckState,
    pub passed: u32,
    pub failed: u32,
    pub pending: u32,
    pub skipped: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Success,
    Failure,
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BranchState {
    Conflicts,
    Behind,
    Mergeable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PullRequestFile {
    pub path: String,
    pub additions: u32,
    pub deletions: u32,
    pub test: bool,
    /// A lockfile or a generated file, which the diff folds by default.
    pub generated: bool,
    /// The viewer marked the file as viewed on GitHub, and it has not changed since.
    pub viewed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum MergeMethod {
    Merge,
    Squash,
    Rebase,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PullRequestEvent {
    pub id: String,
    pub kind: PullRequestEventKind,
    pub author: Option<Author>,
    pub created_at: String,
    /// The text of a comment or a review, or the headline of a commit.
    pub body: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum PullRequestEventKind {
    Comment,
    Approved,
    ChangesRequested,
    Reviewed,
    /// A review of the viewer that GitHub has not published yet.
    PendingReview,
    Commit,
    Merged,
    Closed,
    Reopened,
    ForcePushed,
    ReadyForReview,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ReviewThread {
    pub id: String,
    /// The review that started the thread.
    pub review: Option<String>,
    pub path: String,
    pub line: Option<u32>,
    pub side: DiffSide,
    pub resolved: bool,
    /// The lines changed after the first comment, so `line` no longer names them.
    pub outdated: bool,
    pub can_reply: bool,
    pub can_resolve: bool,
    /// The diff lines the first comment is about.
    pub hunk: String,
    pub comments: Vec<ReviewComment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ReviewComment {
    pub id: String,
    pub author: Option<Author>,
    pub created_at: String,
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DiffSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ReviewEvent {
    Approve,
    RequestChanges,
    Comment,
}

/// What the viewer does to a pull request. GitHub applies it at once, with no offline queue.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PullRequestAction {
    Comment {
        body: String,
    },
    /// `pending` says the viewer already has an unpublished review to submit.
    Review {
        event: ReviewEvent,
        body: String,
        pending: bool,
    },
    /// A comment on one diff line. It waits in the pending review of the viewer.
    Thread {
        path: String,
        line: u32,
        side: DiffSide,
        body: String,
    },
    Reply {
        thread: String,
        body: String,
    },
    Resolve {
        thread: String,
        resolved: bool,
    },
    Merge {
        method: MergeMethod,
        head: String,
    },
    /// Marks a file as viewed, the "Viewed" box of GitHub, or clears it.
    View {
        path: String,
        viewed: bool,
    },
    Close,
    Reopen,
}

/// One changed file with its unified diff. GitHub sends no patch for a binary or a large file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PullRequestPatch {
    pub path: String,
    pub previous_path: Option<String>,
    pub additions: u32,
    pub deletions: u32,
    pub patch: Option<String>,
    /// A lockfile or a generated file, which the diff folds by default.
    pub generated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ProjectItemChoice {
    pub id: ContentId,
    pub kind: ProjectItemKind,
    pub repository: String,
    pub number: u32,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Board {
    pub project: BoardProject,
    pub view: Option<BoardView>,
    pub field: BoardField,
    /// "No <field>" first when some items have no value, then one column per option.
    pub columns: Vec<Column>,
    /// Queued intents GitHub has not acknowledged yet.
    pub pending_count: u32,
    /// When the last full sync finished, in UTC. `None` before the first one.
    pub synced_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct BoardProject {
    pub id: ProjectId,
    pub number: u32,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct BoardView {
    pub number: u32,
    pub name: String,
    /// False when the view sorts by a field: cards move between columns, not within one.
    pub manual_order: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct BoardField {
    pub id: FieldId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Column {
    /// `None` for the "No <field>" column.
    pub option_id: Option<OptionId>,
    pub name: String,
    pub color: Option<String>,
    pub cards: Vec<Card>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Card {
    pub item_id: ItemId,
    /// Rank among the board's cards in project order. GitHub orders a card across every column.
    pub position: u32,
    #[serde(flatten)]
    pub content: ItemContent,
    /// A queued intent GitHub has not acknowledged yet touches this card.
    pub pending: bool,
    /// The last sync changed this card.
    pub updated_by_sync: bool,
}

impl Card {
    pub fn title(&self) -> &str {
        self.content.title()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Type)]
pub struct RateUsage {
    /// Sum of `rateLimit.cost` over every request made by this client.
    pub cost_total: u32,
    pub remaining: Option<u32>,
    pub limit: Option<u32>,
    /// Unix time of the next quota reset, from `x-ratelimit-reset`.
    pub reset_at: Option<u32>,
}

#[cfg(test)]
#[path = "domain.test.rs"]
mod tests;
