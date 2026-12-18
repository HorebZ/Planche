//! Serde mirrors of the GraphQL responses. Private to `github/`; `ops.rs` converts them.

use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub(super) struct RepositoryCatalogData {
    pub viewer: RepositoryViewer,
}

#[derive(Deserialize)]
pub(super) struct RepositoryViewer {
    pub id: String,
    pub repositories: Connection<RepositoryNode>,
}

#[derive(Deserialize)]
pub(super) struct RepositoryLookupData {
    pub viewer: DescriptionViewer,
    pub repository: Option<RepositoryNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RepositoryNode {
    pub id: String,
    pub name_with_owner: String,
    pub url: String,
    pub has_issues_enabled: bool,
    pub is_archived: bool,
    pub owner: RepositoryAccount,
}

#[derive(Deserialize)]
pub(super) struct RepositoryAccount {
    pub __typename: String,
}

#[derive(Deserialize)]
pub(super) struct ActivityData {
    pub viewer: DescriptionViewer,
    pub node: Option<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ActivityNode {
    pub created_at: String,
    pub author: Option<Login>,
    pub timeline_items: Option<Connection<ActivityEntry>>,
    pub closed_by_pull_requests_references: Option<Connection<ClosingPullRequest>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ActivityEntry {
    pub id: String,
    #[serde(rename = "__typename")]
    pub kind: ActivityKind,
    pub created_at: String,
    pub actor: Option<Login>,
    pub author: Option<Login>,
    pub assignee: Option<Login>,
    pub label: Option<ActivityLabel>,
    pub body: Option<String>,
    #[serde(default)]
    pub is_minimized: bool,
}

#[derive(Deserialize)]
pub(super) enum ActivityKind {
    IssueComment,
    CommentDeletedEvent,
    ClosedEvent,
    ReopenedEvent,
    AssignedEvent,
    UnassignedEvent,
    LabeledEvent,
    UnlabeledEvent,
}

#[derive(Deserialize)]
pub(super) struct Login {
    pub login: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ActivityLabel {
    pub name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ClosingPullRequest {
    pub id: String,
    pub number: u32,
    pub title: String,
    pub url: String,
    pub state: PullRequestState,
    pub is_draft: bool,
    pub repository: Repository,
}

#[derive(Deserialize)]
pub(super) struct IssueData {
    pub viewer: DescriptionViewer,
    pub node: Option<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IssueNode {
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub viewer_can_react: bool,
    #[serde(default)]
    pub comment_repository: CommentRepository,
    #[serde(flatten)]
    pub content: Content,
    pub body: String,
    pub viewer_can_assign: bool,
    pub viewer_can_close: bool,
    pub viewer_can_reopen: bool,
    pub viewer_can_label: bool,
    pub viewer_can_update: bool,
    pub viewer_can_delete: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CommentRepository {
    pub is_archived: bool,
    pub is_disabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CommentNode {
    pub comments: CommentConnection,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CommentConnection {
    pub nodes: Vec<Option<Comment>>,
    pub page_info: CommentPageInfo,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CommentPageInfo {
    pub has_previous_page: bool,
    pub start_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Comment {
    pub id: String,
    pub body: String,
    pub created_at: String,
    pub author: Option<Login>,
    pub viewer_did_author: bool,
    pub is_minimized: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AddCommentData {
    pub add_comment: AddCommentPayload,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AddCommentPayload {
    pub client_mutation_id: Option<String>,
    pub comment_edge: Option<CommentEdge>,
}

#[derive(Deserialize)]
pub(super) struct CommentEdge {
    pub node: Comment,
}

#[derive(Deserialize)]
pub(super) struct IssueDescriptionData {
    pub viewer: DescriptionViewer,
    pub node: Option<DescriptionNode>,
}

#[derive(Deserialize)]
pub(super) struct DescriptionViewer {
    pub id: String,
}

#[derive(Deserialize)]
pub(super) struct DescriptionNode {
    pub id: String,
    pub __typename: String,
    pub body: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PageInfo {
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Connection<T> {
    /// Requested for items only.
    #[serde(default)]
    pub total_count: Option<u32>,
    pub page_info: PageInfo,
    pub nodes: Vec<Option<T>>,
}

#[derive(Deserialize)]
pub(super) struct Nodes<T> {
    pub nodes: Vec<Option<T>>,
    #[serde(default, rename = "pageInfo")]
    pub page_info: Option<PageInfo>,
}

#[derive(Deserialize)]
pub(super) struct ViewerData {
    pub viewer: Viewer,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Viewer {
    pub id: String,
    pub login: String,
    pub name: Option<String>,
    pub avatar_url: String,
}

/// An entry of REST `/user/orgs`.
#[derive(Deserialize)]
pub(super) struct Organization {
    pub login: String,
}

#[derive(Deserialize)]
pub(super) struct UserInstallations {
    pub installations: Vec<Installation>,
}

#[derive(Deserialize)]
pub(super) struct Installation {
    pub account: InstallationAccount,
    pub suspended_at: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct InstallationAccount {
    pub login: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Deserialize)]
pub(super) struct ListProjectsData {
    pub user: Option<ProjectsOwner>,
    pub organization: Option<ProjectsOwner>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProjectsOwner {
    pub projects_v2: Connection<ProjectSummary>,
}

#[derive(Deserialize)]
pub(super) struct ProjectSummary {
    pub id: String,
    pub number: u32,
    pub title: String,
    pub closed: bool,
    pub url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProjectBoardData {
    pub account: DescriptionViewer,
    pub viewer: Option<BoardOwner>,
    pub repository_owner: Option<BoardOwner>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BoardOwner {
    pub project_v2: Option<BoardProject>,
}

#[derive(Deserialize)]
pub(super) struct BoardProject {
    #[serde(flatten)]
    pub meta: Project,
    pub items: Connection<Item>,
}

#[derive(Deserialize)]
pub(super) struct ProjectMetaData {
    pub node: Option<Project>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Project {
    pub id: String,
    pub number: u32,
    pub title: String,
    pub url: String,
    pub updated_at: String,
    pub owner: Owner,
    pub viewer_can_update: bool,
    pub fields: Nodes<Field>,
    pub views: Nodes<View>,
}

#[derive(Deserialize)]
pub(super) struct Owner {
    #[serde(rename = "__typename")]
    pub typename: String,
    pub login: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Field {
    pub is_issue_field: Option<bool>,
    pub id: String,
    pub name: String,
    pub data_type: String,
    pub options: Option<Vec<SelectOption>>,
}

#[derive(Deserialize)]
pub(super) struct SelectOption {
    pub id: String,
    pub name: String,
    pub color: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct View {
    pub id: String,
    pub number: u32,
    pub name: String,
    pub layout: String,
    pub filter: Option<String>,
    pub vertical_group_by_fields: Nodes<FieldRef>,
    pub sort_by_fields: Count,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Count {
    pub total_count: u32,
}

#[derive(Deserialize)]
pub(super) struct FieldRef {
    pub id: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ProjectItemsData {
    pub node: Option<ItemsProject>,
}

#[derive(Deserialize)]
pub(super) struct ItemsProject {
    pub items: Connection<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Item {
    pub id: String,
    pub is_archived: bool,
    pub updated_at: String,
    pub field_values: Nodes<FieldValue>,
    pub content: Option<Content>,
}

#[derive(Deserialize)]
#[serde(tag = "__typename", rename_all_fields = "camelCase")]
pub(super) enum FieldValue {
    #[serde(rename = "ProjectV2ItemFieldSingleSelectValue")]
    SingleSelect {
        option_id: Option<String>,
        field: FieldRef,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "__typename", rename_all_fields = "camelCase")]
pub(super) enum Content {
    DraftIssue {
        id: String,
        title: String,
        #[serde(default)]
        body: Option<String>,
        assignees: Nodes<User>,
    },
    Issue {
        id: String,
        number: u32,
        title: String,
        url: String,
        issue_state: IssueState,
        repository: Repository,
        assignees: Nodes<User>,
        labels: Nodes<Label>,
        #[serde(default)]
        created_at: Option<String>,
        #[serde(default)]
        updated_at: Option<String>,
        #[serde(default)]
        author: Option<Author>,
        #[serde(default)]
        comments: Option<CommentCount>,
        #[serde(default)]
        parent: Option<ParentIssue>,
        #[serde(default)]
        sub_issues_summary: Option<crate::domain::SubIssues>,
        #[serde(default)]
        issue_dependencies_summary: Option<DependenciesSummary>,
        #[serde(default)]
        closed_by_pull_requests_references: Option<LinkedPullRequests>,
    },
    PullRequest {
        id: String,
        number: u32,
        title: String,
        url: String,
        pr_state: PullRequestState,
        is_draft: bool,
        repository: Repository,
        assignees: Nodes<User>,
        labels: Nodes<Label>,
        #[serde(default)]
        created_at: Option<String>,
        #[serde(default)]
        updated_at: Option<String>,
        #[serde(default)]
        author: Option<Author>,
        #[serde(default)]
        comments: Option<CommentCount>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Author {
    pub login: String,
    pub avatar_url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CommentCount {
    pub total_count: u32,
}

#[derive(Deserialize)]
pub(super) struct ParentIssue {
    pub title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DependenciesSummary {
    pub blocked_by: u32,
    pub blocking: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LinkedPullRequests {
    pub total_count: u32,
    pub nodes: Vec<Option<LinkedPullRequest>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LinkedPullRequest {
    pub number: u32,
    pub title: String,
    pub pr_state: PullRequestState,
    pub is_draft: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum IssueState {
    Open,
    Closed,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum PullRequestState {
    Open,
    Closed,
    Merged,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Repository {
    pub name_with_owner: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct User {
    pub id: String,
    pub login: String,
    pub avatar_url: String,
}

#[derive(Deserialize)]
pub(super) struct Label {
    pub id: Option<String>,
    pub name: String,
    pub color: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AddDraftIssueData {
    pub add_project_v2_draft_issue: AddedDraft,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AddedDraft {
    pub project_item: NodeId,
}

#[derive(Deserialize)]
pub(super) struct NodeId {
    pub id: String,
}

#[derive(Deserialize)]
pub(super) struct AssignableUsersData {
    pub repository: Option<AssignableRepository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AssignableRepository {
    pub assignable_users: Nodes<User>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RepositoryIssuesNode {
    pub issues: Connection<Content>,
}

#[derive(Deserialize)]
pub(super) struct RepositoryOptionsNode {
    pub labels: Option<Connection<Label>>,
    pub milestones: Option<Connection<RepositoryMilestone>>,
}

#[derive(Deserialize)]
pub(super) struct RepositoryMilestone {
    pub number: u32,
    pub title: String,
}

#[derive(Deserialize)]
pub(super) struct IssuePublicationRepositoryData {
    pub viewer: DescriptionViewer,
    pub repository: Option<IssuePublicationRepository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IssuePublicationRepository {
    pub id: String,
    pub name_with_owner: String,
    pub has_issues_enabled: bool,
    pub is_archived: bool,
    pub is_disabled: bool,
    pub is_blank_issues_enabled: bool,
}

#[derive(Deserialize)]
pub(super) struct DraftIssuePublicationData {
    pub node: Option<DraftIssuePublication>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DraftIssuePublication {
    pub id: String,
    pub is_archived: bool,
    pub project: PublicationProject,
    pub content: Option<PublicationContent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PublicationProject {
    pub id: String,
    pub viewer_can_update: bool,
}

#[derive(Deserialize)]
pub(super) struct PublicationContent {
    pub __typename: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreatedIssueData {
    pub create_issue: CreatedIssuePayload,
}

#[derive(Deserialize)]
pub(super) struct CreatedIssuePayload {
    pub issue: PublishedIssue,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ConvertedIssueData {
    pub convert_project_v2_draft_issue_item_to_issue: ConvertedIssuePayload,
}

#[derive(Deserialize)]
pub(super) struct ConvertedIssuePayload {
    pub item: ConvertedIssueItem,
}

#[derive(Deserialize)]
pub(super) struct ConvertedIssueItem {
    pub id: String,
    pub content: PublishedIssue,
}

#[derive(Deserialize)]
pub(super) struct PublishedIssue {
    pub id: String,
    pub number: u32,
    pub url: String,
    pub parent: Option<DescriptionViewer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RelatedIssueNode {
    pub id: String,
    pub title: String,
    pub number: u32,
    pub url: String,
    pub repository: RelatedIssueRepository,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RelatedIssueRepository {
    pub name_with_owner: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SubIssuePageNode {
    pub parent: Option<RelatedIssueNode>,
    pub viewer_can_update: bool,
    pub sub_issues: Connection<RelatedIssueNode>,
    pub sub_issues_summary: crate::domain::SubIssues,
}

#[derive(Deserialize)]
pub(super) struct SubIssueCandidateNode {
    #[serde(flatten)]
    pub issue: RelatedIssueNode,
    pub parent: Option<RelatedIssueNode>,
}

#[derive(Deserialize)]
pub(super) struct SubIssueParentData {
    pub node: Option<SubIssueParentNode>,
}

#[derive(Deserialize)]
pub(super) struct SubIssueParentNode {
    pub __typename: String,
    pub id: String,
    pub parent: Option<DescriptionViewer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AddSubIssueData {
    pub add_sub_issue: AddSubIssuePayload,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AddSubIssuePayload {
    pub issue: DescriptionViewer,
    pub sub_issue: SubIssueParentNode,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RemoveSubIssueData {
    pub remove_sub_issue: RemoveSubIssuePayload,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RemoveSubIssuePayload {
    pub issue: DescriptionViewer,
    pub sub_issue: DescriptionViewer,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReorderSubIssueData {
    pub reprioritize_sub_issue: ReorderSubIssuePayload,
}

#[derive(Deserialize)]
pub(super) struct ReorderSubIssuePayload {
    pub issue: DescriptionViewer,
}

#[derive(Deserialize)]
pub(super) struct ProjectItemByUrlData {
    pub viewer: DescriptionViewer,
    pub node: Option<Value>,
}

#[derive(Deserialize)]
pub(super) struct ProjectItemByNumberData {
    pub viewer: DescriptionViewer,
    pub repository: Option<ProjectItemByUrlNode>,
}

#[derive(Deserialize)]
pub(super) struct ProjectItemByUrlNode {
    pub node: Option<Value>,
}

#[derive(Deserialize)]
pub(super) struct SearchProjectItemsData {
    pub viewer: DescriptionViewer,
    pub issues: Nodes<Value>,
    #[serde(rename = "pullRequests")]
    pub pull_requests: Nodes<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PullRequestsData {
    pub viewer: PullRequestsViewer,
    pub review: PullRequestSearch,
    pub team_review: PullRequestSearch,
    pub reviewing: PullRequestSearch,
    pub reviewed: PullRequestSearch,
    pub open: PullRequestSearch,
    pub draft: PullRequestSearch,
    pub merged: PullRequestSearch,
    pub closed: PullRequestSearch,
}

#[derive(Deserialize)]
pub(super) struct PullRequestsViewer {
    pub id: String,
    pub login: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PullRequestSearch {
    pub issue_count: u32,
    pub nodes: Vec<Option<PullRequestEntry>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PullRequestEntry {
    pub id: String,
    pub number: u32,
    pub title: String,
    pub url: String,
    pub body: String,
    pub state: PullRequestState,
    pub is_draft: bool,
    pub updated_at: String,
    pub additions: u32,
    pub deletions: u32,
    pub changed_files: u32,
    pub base_ref_name: String,
    pub head_ref_name: String,
    pub review_decision: Option<String>,
    pub repository: RelatedIssueRepository,
    pub author: Option<Author>,
    pub labels: Option<Nodes<Label>>,
    pub latest_opinionated_reviews: Option<Nodes<PullRequestReview>>,
    /// Missing when the GitHub App cannot read checks.
    pub commits: Option<Nodes<PullRequestCommit>>,
}

#[derive(Deserialize)]
pub(super) struct PullRequestReview {
    pub state: String,
    pub author: Option<Author>,
}

#[derive(Deserialize)]
pub(super) struct PullRequestDetailData {
    pub viewer: DescriptionViewer,
    pub node: Option<PullRequestDetailNode>,
}

/// Every section is optional: the GitHub App cannot read checks or teams.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PullRequestDetailNode {
    pub id: Option<String>,
    pub state: Option<String>,
    #[serde(default)]
    pub is_draft: bool,
    pub head_ref_oid: Option<String>,
    pub mergeable: Option<String>,
    pub merge_state_status: Option<String>,
    #[serde(default)]
    pub viewer_did_author: bool,
    #[serde(default)]
    pub viewer_can_close: bool,
    #[serde(default)]
    pub viewer_can_reopen: bool,
    pub repository: Option<MergeRepository>,
    pub author: Option<Login>,
    pub timeline_items: Option<Nodes<TimelineItem>>,
    pub review_threads: Option<Nodes<ReviewThread>>,
    pub review_requests: Option<Nodes<ReviewRequest>>,
    pub latest_reviews: Option<Nodes<LatestReview>>,
    pub files: Option<PullRequestFiles>,
    pub commits: Option<Nodes<PullRequestCommit>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MergeRepository {
    pub viewer_permission: Option<String>,
    pub viewer_default_merge_method: Option<String>,
}

/// One timeline node of any kind. A field its kind does not carry stays empty.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TimelineItem {
    #[serde(rename = "__typename")]
    pub kind: String,
    pub id: Option<String>,
    pub created_at: Option<String>,
    pub body: Option<String>,
    pub state: Option<String>,
    #[serde(default)]
    pub is_minimized: bool,
    pub author: Option<Author>,
    pub actor: Option<Author>,
    pub commit: Option<TimelineCommit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TimelineCommit {
    pub abbreviated_oid: String,
    pub message_headline: String,
    pub committed_date: String,
    pub author: Option<CommitAuthor>,
}

#[derive(Deserialize)]
pub(super) struct CommitAuthor {
    pub user: Option<Author>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReviewThread {
    pub id: String,
    pub is_resolved: bool,
    pub is_outdated: bool,
    pub path: String,
    pub line: Option<u32>,
    pub original_line: Option<u32>,
    pub diff_side: String,
    pub viewer_can_reply: bool,
    pub viewer_can_resolve: bool,
    pub viewer_can_unresolve: bool,
    pub comments: Nodes<ReviewComment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReviewComment {
    pub id: String,
    pub created_at: String,
    pub body: String,
    pub diff_hunk: String,
    pub author: Option<Author>,
    pub pull_request_review: Option<ReviewReference>,
}

#[derive(Deserialize)]
pub(super) struct ReviewReference {
    pub id: String,
}

/// One entry of the REST list of changed files.
#[derive(Deserialize)]
pub(super) struct PullRequestPatch {
    pub filename: String,
    pub previous_filename: Option<String>,
    pub additions: u32,
    pub deletions: u32,
    pub patch: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReviewRequest {
    pub requested_reviewer: Option<Reviewer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Reviewer {
    #[serde(rename = "__typename")]
    pub kind: String,
    pub login: Option<String>,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct LatestReview {
    pub state: String,
    pub author: Option<Reviewer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PullRequestFiles {
    pub total_count: u32,
    pub nodes: Vec<Option<PullRequestFile>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PullRequestFile {
    pub path: String,
    pub additions: u32,
    pub deletions: u32,
    pub viewer_viewed_state: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct PullRequestCommit {
    pub commit: Option<CheckedCommit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CheckedCommit {
    pub status_check_rollup: Option<CheckRollup>,
}

#[derive(Deserialize)]
pub(super) struct CheckRollup {
    pub state: String,
    pub contexts: Option<CheckContexts>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CheckContexts {
    pub check_run_counts_by_state: Option<Vec<StateCount>>,
    pub status_context_counts_by_state: Option<Vec<StateCount>>,
}

#[derive(Deserialize)]
pub(super) struct StateCount {
    pub state: String,
    pub count: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LinkedProjectItemData {
    pub add_project_v2_item_by_id: LinkedProjectItemPayload,
}

#[derive(Deserialize)]
pub(super) struct LinkedProjectItemPayload {
    pub item: LinkedProjectItem,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LinkedProjectItem {
    pub id: String,
    pub is_archived: bool,
    pub project: DescriptionViewer,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RemovedProjectItemData {
    pub delete_project_v2_item: RemovedProjectItemPayload,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RemovedProjectItemPayload {
    pub deleted_item_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IssueDeletionNode {
    pub id: String,
    pub title: String,
    pub number: u32,
    pub viewer_can_delete: bool,
    pub repository: IssueDeletionRepository,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IssueDeletionRepository {
    pub id: String,
    pub name_with_owner: String,
    pub viewer_permission: Option<String>,
    pub has_issues_enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DeleteIssueData {
    pub delete_issue: DeleteIssuePayload,
}

#[derive(Deserialize)]
pub(super) struct DeleteIssuePayload {
    pub repository: DescriptionViewer,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IssueDeletionVerification {
    pub id: String,
    pub viewer_permission: Option<String>,
    pub has_issues_enabled: bool,
    pub issue: Value,
}

#[derive(Deserialize)]
pub(super) struct IssueDeletionVerificationData {
    pub viewer: DescriptionViewer,
    pub target: Value,
    pub node: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IssueStateNode {
    pub id: String,
    #[serde(deserialize_with = "deserialize_issue_state")]
    pub state: crate::domain::IssueState,
    pub state_reason: Option<String>,
    pub viewer_can_close: bool,
    pub viewer_can_reopen: bool,
    pub viewer_can_update: bool,
}

fn deserialize_issue_state<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<crate::domain::IssueState, D::Error> {
    #[derive(Deserialize)]
    #[serde(rename_all = "UPPERCASE")]
    enum State {
        Open,
        Closed,
    }
    Ok(match State::deserialize(deserializer)? {
        State::Open => crate::domain::IssueState::Open,
        State::Closed => crate::domain::IssueState::Closed,
    })
}

#[derive(Deserialize)]
pub(super) struct MappedProjectStatusData {
    pub node: Option<MappedProjectStatusNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MappedProjectStatusNode {
    pub project: NodeId,
    pub field_values: Connection<MappedStatusValue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MappedStatusValue {
    pub option_id: Option<String>,
    pub field: Option<NodeId>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IssueLabelsNode {
    pub viewer_can_label: bool,
    pub labels: Option<Connection<Label>>,
    pub repository: Option<IssueLabelRepository>,
}

#[derive(Deserialize)]
pub(super) struct IssueLabelRepository {
    pub labels: Option<Connection<Label>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IssueLabelsMutationData {
    pub add_labels_to_labelable: Option<IssueLabelsMutation>,
    pub remove_labels_from_labelable: Option<IssueLabelsMutation>,
}

#[derive(Deserialize)]
pub(super) struct IssueLabelsMutation {
    pub labelable: Option<NodeId>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OrganizationPriorityNode {
    pub viewer_can_update_metadata: Option<bool>,
    pub repository: OrganizationPriorityRepository,
    pub issue_field_values: Option<Connection<OrganizationPriorityValue>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OrganizationPriorityRepository {
    pub owner: OrganizationPriorityOwner,
    pub issue_fields: Option<Connection<OrganizationPriorityField>>,
}

#[derive(Deserialize)]
pub(super) struct OrganizationPriorityOwner {
    #[serde(rename = "__typename")]
    pub kind: String,
    pub id: String,
    pub login: String,
}

#[derive(Deserialize)]
pub(super) struct OrganizationPriorityField {
    pub id: Option<String>,
    pub name: Option<String>,
    pub options: Option<Vec<SelectOption>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OrganizationPriorityValue {
    pub field: Option<NodeId>,
    pub option_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SetOrganizationPriorityData {
    pub set_issue_field_value: Option<SetOrganizationPriorityPayload>,
}

#[derive(Deserialize)]
pub(super) struct SetOrganizationPriorityPayload {
    pub issue: Option<NodeId>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DependencyPageNode {
    pub id: String,
    pub viewer_can_update_metadata: Option<bool>,
    pub issue_dependencies_summary: DependencyTotals,
    pub blocked_by: Option<Connection<DependencyIssueNode>>,
    pub blocking: Option<Connection<DependencyIssueNode>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DependencyTotals {
    pub total_blocked_by: u32,
    pub total_blocking: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DependencyIssueNode {
    #[serde(flatten)]
    pub reference: RelatedIssueNode,
    pub state: IssueState,
    pub viewer_can_update_metadata: Option<bool>,
    pub issue_dependencies_summary: Option<DependenciesSummary>,
}

#[derive(Deserialize)]
pub(super) struct DependencyReferencesData {
    pub viewer: DescriptionViewer,
    pub nodes: Vec<Option<serde_json::Value>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DependencyMutationData {
    pub add_blocked_by: Option<DependencyMutation>,
    pub remove_blocked_by: Option<DependencyMutation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DependencyMutation {
    pub issue: Option<DependencyReceipt>,
    pub blocking_issue: Option<DependencyReceipt>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DependencyReceipt {
    pub id: String,
    pub issue_dependencies_summary: DependenciesSummary,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DependencyBoardIssue {
    pub id: String,
    pub state: IssueState,
    pub assignees: Count,
    pub issue_dependencies_summary: DependencyBoardSummary,
    pub blocked_by: Connection<DependencyBoardBlocker>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DependencyBoardSummary {
    pub total_blocked_by: u32,
}

#[derive(Deserialize)]
pub(super) struct DependencyBoardBlocker {
    pub id: String,
    pub state: IssueState,
}
