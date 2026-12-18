/**
 * A fake Rust backend for the browser. `bun run dev` loads it when the URL has `?mock=<scenario>`,
 * so Playwright renders the app without Tauri. The data is the mockup's.
 */
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { applyIntent } from "../../board/moveCard";
import type {
  AppError,
  AuthStatus,
  Board,
  CommentSubmission,
  DependencyBoard,
  DependencyIssue,
  DependencyPage,
  DependencyStatus,
  Intent,
  IssueActivity,
  IssueDescription,
  IssueIntent,
  IssueStateTarget,
  IssueStatusMapping,
  Label,
  PrioritySource,
  ProjectItemChoice,
  ProjectList,
  ProjectMeta,
  PublicationChange,
  PublicationReceipt,
  PullRequestAction,
  PullRequestEvent,
  RelatedIssue,
  RepositoryIssueFilter,
  RepositoryIssueShortcut,
  RepositoryIssues,
  SelectedRepository,
  SubIssuePage,
  SyncPrefs,
} from "../bindings.types";
import { issueActivity } from "./activity.fixtures";
import { draft, pullRequest } from "./card.fixtures";
import { issueDescription, MARKDOWN_BODY } from "./description.fixtures";
import { issueRecord } from "./issue.fixtures";
import { pullRequestDetail, pullRequestPatches, pullRequests } from "./pull-request.fixtures";
import { repository } from "./repository.fixtures";
import {
  repositoryIssueOptions,
  repositoryIssueSource,
  repositoryIssues,
} from "./repository-issues.fixtures";
import { repositoryShowcase, SHOWCASE_DESCRIPTION } from "./repository-showcase.fixtures";
import {
  boardFor,
  mockupBoard,
  onboarding,
  PROJECT,
  people,
  projects,
  type Scenario,
  signedIn,
  signedOut,
  statusFor,
} from "./scenarios.fixtures";
import { relatedIssue } from "./sub-issues.fixtures";
import { updateStatus } from "./update.fixtures";
import { user } from "./user.fixtures";

/** Counts calls per command, for tests that check a refetch. */
export const calls: Record<string, number> = {};

export function installMockBackend(scenario: Scenario) {
  const postedPullRequestEvents: PullRequestEvent[] = [];
  const viewedPullRequestFiles = new Set<string>();
  for (const command of Object.keys(calls)) {
    delete calls[command];
  }

  mockWindows("main");

  const repositoryMetadata = [
    repository(),
    repository({
      id: "R_disabled",
      full_name: "HorebZ/disabled",
      url: "https://github.com/HorebZ/disabled",
      has_issues: false,
    }),
    repository({
      id: "R_second",
      full_name: "HorebZ/second-page",
      url: "https://github.com/HorebZ/second-page",
    }),
    repository({
      id: "R_archived",
      full_name: "HorebZ/archived",
      url: "https://github.com/HorebZ/archived",
      archived: true,
    }),
    repository({
      id: "R_org",
      full_name: "planche/core",
      url: "https://github.com/planche/core",
      owner_is_org: true,
    }),
    repository({
      id: "R_external",
      full_name: "external/public",
      url: "https://github.com/external/public",
      owner_is_org: true,
    }),
  ];
  const repositoryKey = (account: unknown) => `planche:mock:repositories:${account}`;
  const selectedRepositories = (account: unknown): SelectedRepository[] =>
    JSON.parse(sessionStorage.getItem(repositoryKey(account)) ?? "[]");
  const saveRepositories = (account: unknown, selected: SelectedRepository[]) => {
    sessionStorage.setItem(repositoryKey(account), JSON.stringify(selected));

    return structuredClone(selected);
  };
  let repositoryOffline = scenario === "offline";
  if (scenario === "showcase" && signedIn.id) {
    const repositories = [
      "withastro/astro",
      "tauri-apps/tauri",
      "zed-industries/zed",
      "camille-r/orbit",
      "planche/aurora",
    ].map((full_name, index) =>
      repository({
        id: `R_showcase_${index}`,
        full_name,
        url: `https://github.com/${full_name}`,
        owner_is_org: !full_name.startsWith("camille-r/"),
      }),
    );
    repositoryMetadata.push(...repositories);
    saveRepositories(
      signedIn.id,
      [repositoryMetadata[0], ...repositories].map((repository) => ({
        repository,
        unavailable: false,
      })),
    );
  }
  const repositorySource = scenario === "showcase" ? repositoryShowcase() : repositoryIssueSource();
  const mayDelete = scenario === "issue-deletion" || scenario === "issue-deletion-refused";
  const deletedIssues = new Set<string>();
  const pendingDeletions = new Set<string>();
  const repositoryOptions = repositoryIssueOptions(
    scenario === "showcase"
      ? {
          labels: [
            ...new Map(
              repositorySource.flatMap(({ issue }) =>
                issue.labels.map((label) => [label.name, label] as const),
              ),
            ).values(),
          ],
        }
      : {},
  );
  const issueCacheKey = (args: Record<string, unknown>) =>
    `planche:mock:repository-issues:${args.account}:${args.id}:${JSON.stringify(args.filter)}`;
  const shortcutKey = (args: Record<string, unknown>) =>
    `planche:mock:repository-shortcuts:${args.account}:${args.id}`;
  const savedShortcuts = (args: Record<string, unknown>): RepositoryIssueShortcut[] =>
    JSON.parse(sessionStorage.getItem(shortcutKey(args)) ?? "[]");
  const savedIssues = (args: Record<string, unknown>): RepositoryIssues | null => {
    const data: RepositoryIssues | null = JSON.parse(
      sessionStorage.getItem(issueCacheKey(args)) ?? "null",
    );
    if (data && deletedIssues.size) {
      data.issues = data.issues.filter(
        (issue) => !(issue.kind === "issue" && deletedIssues.has(issue.id)),
      );
      data.columns = data.columns?.map((column) => ({
        ...column,
        items: column.items.filter((id) => !deletedIssues.has(id)),
      }));
    }
    return data;
  };
  let prefs: SyncPrefs = { interval: "five_minutes", on_wake: true };
  let auth = structuredClone(onboarding(scenario) ? signedOut : signedIn);
  const savedAccounts = new Map<string, AuthStatus>();
  if (auth.id) {
    savedAccounts.set(auth.id, structuredClone(auth));
  }
  if (scenario === "accounts") {
    savedAccounts.set("U_WORK", {
      ...structuredClone(signedIn),
      id: "U_WORK",
      login: "camille-work",
      mode: "oauth",
    });
  }
  let board = boardFor(scenario);
  if (mayDelete && board) {
    const shared = repositorySource.find(({ issue }) => issue.id === "I_repo_122")?.issue;
    if (shared) {
      board.columns[1].cards.unshift({
        ...shared,
        item_id: "PVTI_shared_deletion",
        position: 0,
        pending: false,
        updated_by_sync: false,
      });
    }
  }
  if (scenario === "dependency-board" && board) {
    board.columns[0].cards.push(
      draft({
        item_id: "PVTI_dependency_draft",
        id: "DI_dependency_draft",
        title: "Release draft",
      }),
    );
  }
  const boards = new Map<string, Board>();
  let boardError = scenario === "board-error";
  let status = statusFor(scenario);
  let projectError = scenario === "projects-error" || scenario === "valid-projects-error";
  let projectList: ProjectList = structuredClone(
    scenario === "projects-empty" || projectError
      ? { owners: [], sso_blocked: [] }
      : scenario === "projects-sso"
        ? { owners: [], sso_blocked: ["acme-sso"] }
        : scenario === "projects-partial-sso"
          ? { ...projects, sso_blocked: ["acme-sso"] }
          : projects,
  );
  const changed = (project = PROJECT) => emit("board-changed", { project_id: project });
  let dispatchSeq = 0;
  const comments = new Map<string, CommentSubmission[]>();
  const publications = new Map<string, PublicationReceipt>();
  const externalPullRequest = pullRequest({
    id: "PR_910",
    item_id: "PVTI_910",
    number: 910,
    title: "Review the installation guide",
    url: "https://github.com/HorebZ/Planche/pull/910",
  });
  const references = [
    relatedIssue(223, "Column counter ignores filtered cards"),
    relatedIssue(802, "Finish documentation"),
    relatedIssue(803, "Check the keyboard"),
    relatedIssue(804, "Publish the release"),
    relatedIssue(805, "Add the new example"),
    relatedIssue(806, "Previous parent"),
  ];
  const subIssues = new Map<string, RelatedIssue[]>([
    ["I_223", [relatedIssue(226, "Show linked PRs in issue detail")]],
    ["I_226", references.slice(1, 4)],
    ["I_806", [references[4]]],
  ]);
  const subIssuePending = new Set<string>();
  const parentOf = (child: string) => {
    const parent = [...subIssues].find(([, children]) =>
      children.some((issue) => issue.id === child),
    );

    return references.find((issue) => issue.id === parent?.[0]) ?? null;
  };
  const commentSequences = new Map<string, number>();
  const activities = new Map<string, IssueActivity>();
  let failNextComment = false;
  const pendingLabels = new Set<string>();
  const labelCatalog = [
    ...repositoryOptions.labels,
    { id: "L_docs", name: "documentation", color: "0075ca" },
  ];
  const applyLabels = (current: Label[], add: Label[], remove: string[]) => [
    ...current.filter((label) => !label.id || !remove.includes(label.id)),
    ...add.filter((label) => !current.some((old) => old.id === label.id)),
  ];
  const projectPriorities = new Map<string, string | null>();
  const organizationPriorities = new Map<string, string | null>();
  const pendingPriorities = new Set<string>();
  let dependencyBoardOffline = false;
  const pendingDependencies = new Set<string>();
  const dependencyIssues: DependencyIssue[] = [
    {
      issue: {
        ...relatedIssue(901, "Publish API"),
        repository: "example/api",
        url: "https://github.com/example/api/issues/901",
      },
      state: "open",
      can_manage: true,
    },
    {
      issue: {
        ...relatedIssue(902, "Approve release"),
        repository: "example/api",
        url: "https://github.com/example/api/issues/902",
      },
      state: "closed",
      can_manage: true,
    },
    {
      issue: {
        ...relatedIssue(903, "Update documentation"),
        repository: "example/api",
        url: "https://github.com/example/api/issues/903",
      },
      state: "open",
      can_manage: true,
    },
    {
      issue: {
        ...relatedIssue(904, "Roll out to customers"),
        repository: "example/api",
        url: "https://github.com/example/api/issues/904",
      },
      state: "open",
      can_manage: false,
    },
  ];
  let dependencies = scenario.startsWith("dependencies")
    ? [
        { dependent: "I_226", blocker: "I_901" },
        { dependent: "I_226", blocker: "I_902" },
        { dependent: "I_904", blocker: "I_226" },
      ]
    : [];
  const pendingStates = new Set<string>();
  const mappings = new Map<string, IssueStatusMapping[]>();
  const changeState = (content: string, target: IssueStateTarget) => {
    const state = target === "open" ? "open" : "closed";
    for (const source of [board, ...boards.values()]) {
      for (const card of source?.columns.flatMap((column) => column.cards) ?? []) {
        if (card.kind === "issue" && card.id === content) {
          card.state = state;
        }
      }
    }
    for (const { issue } of repositorySource) {
      if (issue.id === content) {
        issue.state = state;
      }
    }
    const dependency = dependencyIssues.find((entry) => entry.issue.id === content);
    if (dependency) {
      dependency.state = state;
    }
    pendingStates.delete(content);
    return emit("issue-changed", { account: auth.id, content, state_changed: true, error: null });
  };

  const issueFor = (content: string) => {
    const ref = dependencyIssues.find((entry) => entry.issue.id === content);
    const related = ref
      ? {
          kind: "issue" as const,
          id: ref.issue.id,
          title: ref.issue.title,
          number: ref.issue.number,
          url: ref.issue.url,
          repo: ref.issue.repository,
          state: ref.state,
          assignees: [],
          labels: [],
        }
      : undefined;
    const record = issueRecord({
      content:
        board?.columns
          .flatMap((column) => column.cards)
          .find((card) => card.kind === "issue" && card.id === content) ??
        repositorySource.find(({ issue }) => issue.id === content)?.issue ??
        related ??
        issueRecord().content,
    });
    if (record.permissions && record.content.kind === "issue") {
      record.permissions.delete = mayDelete;
      record.permissions.close = record.content.state === "open";
      record.permissions.reopen = record.content.state === "closed";
    }
    return record;
  };
  const descriptions = new Map<string, IssueDescription>();
  if (scenario === "showcase") {
    descriptions.set(`${signedIn.id}:I_repo_122`, issueDescription({ body: SHOWCASE_DESCRIPTION }));
  }
  let descriptionError = scenario === "description-error";
  let descriptionDenied = scenario === "description-denied";
  let unlock: (() => void) | undefined;
  let oauthActive = false;
  let organizationsActive = false;
  let update = updateStatus();
  const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
    check_updates: () => update,
    download_update: async () => {
      update = { ...update, phase: "downloading", received: 1024, total: 2048 };
      await emit("update-changed", update);
      update = { ...update, phase: "ready", received: 2048 };
      await emit("update-changed", update);

      return update;
    },
    install_update: () => null,
    open_update_download: () => null,
    copy_to_clipboard: () => null,
    auth_oauth_start: () => {
      oauthActive = true;
      organizationsActive = false;

      return { user_code: "ABCD-EFGH", interval: 1 };
    },
    auth_organizations_start: () => {
      oauthActive = true;
      organizationsActive = true;

      return { user_code: "ABCD-EFGH", interval: 1 };
    },
    auth_oauth_copy_code: () => {
      if (scenario === "oauth-copy-error") {
        throw {
          kind: "Auth",
          message: "Could not copy the code. Select and copy it manually.",
        } satisfies AppError;
      }

      return null;
    },
    auth_oauth_poll: () => {
      if (!oauthActive || scenario === "oauth-denied") {
        throw {
          kind: "Auth",
          message: "GitHub sign-in: authorization was declined; start sign-in again",
        } satisfies AppError;
      }

      if (scenario === "oauth-waiting") {
        return null;
      }
      auth = {
        ...structuredClone(signedIn),
        ...(scenario === "accounts" && !organizationsActive
          ? { id: "U_ADDED", login: "camille-added" }
          : {}),
        mode: "oauth",
        organizations_connected: organizationsActive,
      };

      if (auth.id) {
        savedAccounts.set(auth.id, structuredClone(auth));
      }
      return auth;
    },
    auth_oauth_cancel: () => {
      oauthActive = false;

      return null;
    },
    auth_status: async () => {
      if (scenario === "locked") {
        await new Promise<void>((resolve) => {
          unlock = resolve;
        });
      }

      if (scenario === "unlock-cancelled" && calls.auth_status === 1) {
        throw {
          kind: "Auth",
          message: "Authentication cancelled. Try again when you're ready.",
        } satisfies AppError;
      }

      return auth;
    },
    auth_set_token: async (args) => {
      if (scenario === "checking") {
        return new Promise(() => {});
      }

      await new Promise((resolve) => setTimeout(resolve, 600));

      if (scenario === "invalid" && args.token === "ghp_wrong") {
        throw { kind: "Auth", message: "token rejected by GitHub (401)" } satisfies AppError;
      }

      auth =
        scenario === "accounts"
          ? { ...structuredClone(signedIn), id: "U_ADDED", login: "camille-added" }
          : structuredClone(signedIn);
      if (auth.id) {
        savedAccounts.set(auth.id, structuredClone(auth));
      }

      return auth;
    },
    auth_accounts: () =>
      [...savedAccounts.values()].map((saved) => ({
        id: saved.id,
        login: saved.login,
        avatar_url: saved.avatar_url,
        mode: saved.mode,
        active: saved.id === auth.id,
      })),
    auth_switch_account: (args) => {
      const saved = savedAccounts.get(String(args.id));
      if (!saved) {
        throw { kind: "Auth", message: "Account is no longer saved" } satisfies AppError;
      }
      auth = structuredClone(saved);
      return auth;
    },
    auth_sign_out: () => {
      if (auth.id) {
        savedAccounts.delete(auth.id);
      }
      auth = structuredClone(savedAccounts.values().next().value ?? signedOut);

      return null;
    },
    list_projects: () => {
      if (projectError) {
        throw { kind: "GitHub", message: "Projects are inaccessible (403)" } satisfies AppError;
      }

      return projectList;
    },
    cached_projects: () => projectList,
    cached_repositories: (args) => selectedRepositories(args.account),
    repository_catalog: (args) => {
      if (scenario === "offline") {
        throw { kind: "Network", message: "Network unreachable" } satisfies AppError;
      }
      const filtered = repositoryMetadata.filter(
        (repository) =>
          repository.id !== "R_external" &&
          repository.owner_is_org === (args.source === "organizations") &&
          repository.full_name.toLowerCase().includes(String(args.search).toLowerCase()),
      );
      const start = args.after ? Number(args.after) : 0;

      return {
        repositories: structuredClone(filtered.slice(start, start + 2)),
        next_cursor: start + 2 < filtered.length ? String(start + 2) : null,
      };
    },
    select_repository: (args) => {
      if (scenario === "offline") {
        throw { kind: "Network", message: "Network unreachable" } satisfies AppError;
      }
      const reference = String(args.reference)
        .trim()
        .replace(/^https:\/\/github\.com\//, "")
        .replace(/\/$/, "");
      const repository = repositoryMetadata.find(
        (repository) => repository.full_name.toLowerCase() === reference.toLowerCase(),
      );
      if (!repository?.has_issues) {
        throw {
          kind: "Invalid",
          message: repository
            ? "Issues are disabled for this repository."
            : "Repository unavailable with your current GitHub access.",
        } satisfies AppError;
      }
      const selected = selectedRepositories(args.account);

      return saveRepositories(args.account, [
        ...selected.filter((saved) => saved.repository.id !== repository.id),
        { repository, unavailable: false },
      ]);
    },
    remove_repository: (args) =>
      saveRepositories(
        args.account,
        selectedRepositories(args.account).filter((saved) => saved.repository.id !== args.id),
      ),
    refresh_repository: (args) => {
      if (scenario === "offline") {
        throw { kind: "Network", message: "Network unreachable" } satisfies AppError;
      }
      const selected = selectedRepositories(args.account);
      const saved = selected.find((saved) => saved.repository.id === args.id);
      if (!saved) {
        return null;
      }
      const repository = repositoryMetadata.find((repository) => repository.id === args.id);
      const refreshed = repository
        ? { repository, unavailable: false }
        : { ...saved, unavailable: true };
      saveRepositories(
        args.account,
        selected.map((saved) => (saved.repository.id === args.id ? refreshed : saved)),
      );

      return structuredClone(refreshed);
    },

    cached_repository_issues: (args) => savedIssues(args),
    refresh_repository_issues: (args) => {
      if (repositoryOffline) {
        return { kind: "offline", data: savedIssues(args) };
      }
      if (!repositoryMetadata.some((repository) => repository.id === args.id)) {
        sessionStorage.removeItem(issueCacheKey(args));
        return { kind: "unavailable" };
      }
      const filter = args.filter as RepositoryIssueFilter;
      const matches = repositorySource.filter(
        ({ issue, milestone }) =>
          !deletedIssues.has(issue.id) &&
          (filter.state === "all" || filter.state === issue.state) &&
          (filter.milestone === null || filter.milestone === milestone) &&
          (!filter.labels.length ||
            issue.labels.some((label) => filter.labels.includes(label.name))),
      );
      const start = args.after ? Number(args.after) : 0;
      const end = Math.min(start + 50, matches.length);
      const data = repositoryIssues({
        issues: [
          ...(start ? (savedIssues(args)?.issues ?? []) : []),
          ...matches.slice(start, end).map(({ issue }) => issue),
        ],
        next_cursor: end < matches.length ? String(end) : null,
        complete: end === matches.length,
      });
      for (const column of data.columns ?? []) {
        column.items = data.issues.flatMap((issue) =>
          issue.kind === "issue" &&
          repositorySource.find((source) => source.issue.id === issue.id)?.status === column.status
            ? [issue.id]
            : [],
        );
      }
      sessionStorage.setItem(issueCacheKey(args), JSON.stringify(data));
      return { kind: "ready", data };
    },
    cached_repository_issue_options: () => structuredClone(repositoryOptions),
    refresh_repository_issue_options: () => structuredClone(repositoryOptions),
    repository_issue_shortcuts: (args) => savedShortcuts(args),
    save_repository_issue_shortcut: (args) => {
      const existing = savedShortcuts(args);
      let number = existing.length + 1;
      while (existing.some((shortcut) => shortcut.name.toLowerCase() === `filtre ${number}`)) {
        number += 1;
      }
      const shortcut = {
        id: crypto.randomUUID(),
        name: `Filtre ${number}`,
        filter: args.filter as RepositoryIssueFilter,
      };
      const result = [...existing, shortcut];
      sessionStorage.setItem(shortcutKey(args), JSON.stringify(result));
      return structuredClone(result);
    },
    rename_repository_issue_shortcut: (args) => {
      const existing = savedShortcuts(args);
      const name = String(args.name).trim();
      if (
        !name ||
        existing.some(
          (shortcut) =>
            shortcut.id !== args.shortcut && shortcut.name.toLowerCase() === name.toLowerCase(),
        )
      ) {
        throw {
          kind: "Invalid",
          message: !name ? "Enter a filter name." : "A saved filter already uses this name.",
        } satisfies AppError;
      }
      if (!existing.some((shortcut) => shortcut.id === args.shortcut)) {
        throw {
          kind: "Invalid",
          message: "This saved filter no longer exists.",
        } satisfies AppError;
      }
      const result = existing.map((shortcut) =>
        shortcut.id === args.shortcut ? { ...shortcut, name } : shortcut,
      );
      sessionStorage.setItem(shortcutKey(args), JSON.stringify(result));
      return structuredClone(result);
    },
    delete_repository_issue_shortcut: (args) => {
      const result = savedShortcuts(args).filter((shortcut) => shortcut.id !== args.shortcut);
      sessionStorage.setItem(shortcutKey(args), JSON.stringify(result));
      return result;
    },

    open_project: () => null,
    current_project: () =>
      onboarding(scenario) || scenario.startsWith("projects-") ? null : PROJECT,
    get_project: (args): ProjectMeta => {
      const source = boards.get(String(args.projectId)) ?? board;
      return {
        id: String(args.projectId),
        number: 1,
        title: boards.get(String(args.projectId))?.project.title ?? "Planche — v1.2",
        url: "",
        owner: "planche",
        owner_is_org: true,
        can_update: scenario !== "readonly-project",
        updated_at: "",
        fields: source
          ? [
              {
                id: source.field.id,
                name: source.field.name,
                data_type: "SINGLE_SELECT",
                options: source.columns.flatMap((column) =>
                  column.option_id
                    ? [{ id: column.option_id, name: column.name, color: column.color ?? "GRAY" }]
                    : [],
                ),
              },
            ]
          : [],
        views: [
          {
            id: "PVTV_1",
            number: 1,
            name: "Board",
            layout: "Board",
            filter: null,
            group_by: null,
            manual_order: true,
          },
          {
            id: "PVTV_2",
            number: 2,
            name: "Planning",
            layout: "Board",
            filter: null,
            group_by: null,
            manual_order: true,
          },
        ],
      };
    },
    pull_requests: () => pullRequests(),
    pull_request_detail: (args) => {
      const detail = pullRequestDetail({ id: String(args.content) });

      return {
        ...detail,
        timeline: [...detail.timeline, ...postedPullRequestEvents],
        files: detail.files.map((file) => ({
          ...file,
          viewed: viewedPullRequestFiles.has(file.path),
        })),
      };
    },
    pull_request_patches: () => pullRequestPatches(),
    pull_request_action: (args) => {
      const action = args.action as PullRequestAction;

      if (action.type === "view") {
        if (action.viewed) {
          viewedPullRequestFiles.add(action.path);
        } else {
          viewedPullRequestFiles.delete(action.path);
        }
      }

      if (action.type === "comment" || action.type === "review") {
        postedPullRequestEvents.push({
          id: `posted-${postedPullRequestEvents.length}`,
          kind:
            action.type === "comment"
              ? "comment"
              : action.event === "approve"
                ? "approved"
                : action.event === "request_changes"
                  ? "changes_requested"
                  : "reviewed",
          author: { login: "you", avatar_url: "" },
          created_at: new Date().toISOString(),
          body: action.body || null,
        });
      }

      return null;
    },
    find_project_items: (args): ProjectItemChoice[] => {
      const query = String(args.query ?? "").toLowerCase();
      const candidates = [
        ...(board?.columns.flatMap((column) => column.cards) ?? []),
        externalPullRequest,
      ];

      return candidates.flatMap((candidate) => {
        if (candidate.kind !== "issue" && candidate.kind !== "pull_request") {
          return [];
        }
        const number = query.match(/^#?(\d+)$/)?.[1];
        const matches = args.repository
          ? candidate.repo.toLowerCase() === String(args.repository).toLowerCase() &&
            (number
              ? candidate.number === Number(number)
              : candidate.title.toLowerCase().includes(query))
          : candidate.url.toLowerCase() === query;

        return matches
          ? [
              {
                id: candidate.id,
                kind: candidate.kind,
                title: candidate.title,
                repository: candidate.repo,
                url: candidate.url,
                number: candidate.number,
              },
            ]
          : [];
      });
    },
    get_board: (args) => {
      if (boardError) {
        throw { kind: "Cache", message: "Could not read the local cache" } satisfies AppError;
      }

      const source = boards.get(String(args.projectId)) ?? board;

      return source && args.viewId === "PVTV_2"
        ? { ...source, view: { number: 2, name: "Planning", manual_order: true } }
        : source;
    },
    resolve_issue: (args) => {
      if (descriptionDenied) {
        return null;
      }

      const card = board?.columns
        .flatMap((column) => column.cards)
        .find((card) => card.kind === "issue" && card.url === args.url);

      return card?.kind === "issue"
        ? card.id
        : (repositorySource.find(({ issue }) => issue.url === args.url)?.issue.id ??
            dependencyIssues.find((entry) => entry.issue.url === args.url)?.issue.id ??
            null);
    },
    cached_issue: (args) =>
      descriptionDenied || deletedIssues.has(String(args.content))
        ? null
        : issueFor(String(args.content)),
    refresh_issue: (args) =>
      descriptionDenied || deletedIssues.has(String(args.content))
        ? { status: "unavailable" }
        : {
            status: scenario === "offline" ? "offline" : "ready",
            issue: issueFor(String(args.content)),
          },
    cached_issue_comments: (args) =>
      structuredClone(comments.get(`${args.account}:${args.content}`) ?? []),
    get_sub_issues: (args): SubIssuePage => {
      if (descriptionDenied) {
        throw { kind: "NotFound", message: "Sub-issues are unavailable." } satisfies AppError;
      }
      const children = subIssues.get(String(args.content)) ?? [];
      const start = Number(args.after ?? 0);

      return {
        parent: parentOf(String(args.content)),
        children: children.slice(start, start + 2),
        summary: { completed: 0, total: children.length },
        next_cursor: children.length > start + 2 ? String(start + 2) : null,
        can_manage: true,
      };
    },
    sub_issue_change_pending: (args) => subIssuePending.has(String(args.content)),
    project_issue_priority: (args): PrioritySource => {
      const key = `${args.project}:${args.item}`;
      return {
        owner: (boards.get(String(args.project)) ?? board)?.project.title ?? "Planche",
        can_update: scenario !== "readonly-project",
        pending: pendingPriorities.has(key),
        fields: [
          {
            id: "F_project_priority",
            name: "Release priority",
            selected: projectPriorities.get(key) ?? (projectPriorities.has(key) ? null : "P1"),
            options: [
              { id: "P1", name: "P1", color: "RED" },
              { id: "P2", name: "P2", color: "BLUE" },
            ],
          },
        ],
      };
    },
    organization_issue_priority: (args): PrioritySource | null => {
      if (scenario !== "priority") {
        return null;
      }
      const content = String(args.content);
      return {
        owner: "planche",
        can_update: content !== "I_223",
        pending: pendingPriorities.has(content),
        fields: [
          {
            id: "F_org_priority",
            name: "Team priority",
            selected: organizationPriorities.has(content)
              ? (organizationPriorities.get(content) ?? null)
              : "low",
            options: [
              { id: "high", name: "High", color: "RED" },
              { id: "low", name: "Low", color: "BLUE" },
            ],
          },
        ],
      };
    },
    cached_issue_labels: (args) => ({
      catalog: labelCatalog,
      pending: pendingLabels.has(String(args.content)),
    }),
    refresh_issue_label_catalog: () => ({ status: "ready", labels: labelCatalog }),
    issue_state_pending: (args) => pendingStates.has(String(args.content)),
    issue_status_mappings: (args) => {
      const key = `${args.account}:${args.project}`;
      if (Array.isArray(args.change)) {
        mappings.set(key, structuredClone(args.change));
      }
      return structuredClone(mappings.get(key) ?? []);
    },
    issue_deletion_pending: (args) => pendingDeletions.has(String(args.content)),
    get_dependency_board: (args): DependencyBoard => {
      if (dependencyBoardOffline) {
        throw {
          kind: "Network",
          message: "Dependency verification could not reach GitHub.",
        } satisfies AppError;
      }
      return {
        issues: (args.ids as string[]).map((id) => {
          const { content } = issueFor(id);
          let classification: DependencyStatus = { status: "unverified" };
          if (content.kind === "issue") {
            if (content.state === "closed") {
              classification = { status: "closed" };
            } else if (id === "I_226" || id === "I_repo_122") {
              classification = { status: "blocked", open_blockers: 1 };
            } else if (id !== "I_223") {
              classification = content.assignees.length
                ? { status: "assigned", assignees: content.assignees.length }
                : { status: "available" };
            }
          }
          return { id, classification };
        }),
        warning: null,
      };
    },
    get_issue_dependencies: (args): DependencyPage => {
      const incoming = args.direction === "blocked_by";
      const source = incoming ? "dependent" : "blocker";
      const target = incoming ? "blocker" : "dependent";
      const entries = dependencies
        .filter((pair) => pair[source] === args.content)
        .flatMap((pair) => dependencyIssues.find((entry) => entry.issue.id === pair[target]) ?? []);
      const start = Number(args.after ?? 0);
      const hidden = scenario.startsWith("dependencies") && args.content === "I_226" && incoming;
      return {
        issues: structuredClone(entries.slice(start, start + 1)),
        total: entries.length + Number(hidden),
        inaccessible: hidden && start + 1 >= entries.length,
        next_cursor: start + 1 < entries.length ? String(start + 1) : null,
        can_manage: true,
      };
    },
    find_issue_dependencies: (args) => {
      const query = String(args.query);
      return structuredClone(
        dependencyIssues.filter(
          ({ issue }) =>
            (args.repository === null && issue.url === query) ||
            (issue.repository === args.repository &&
              issue.title.toLowerCase().includes(query.toLowerCase())),
        ),
      );
    },
    issue_dependency_pending: (args) => pendingDependencies.has(String(args.content)),
    resolve_sub_issue_candidate: (args) => {
      const issue = references.find((issue) => issue.url === args.url);
      if (!issue) {
        throw { kind: "NotFound", message: "That issue is unavailable." } satisfies AppError;
      }

      return { issue, parent: parentOf(issue.id) };
    },
    issue_publication: (args) => {
      const key = `${args.account}:${args.key}`;
      const existing = publications.get(key);
      const change = args.change as PublicationChange | null;

      if (change?.type === "clear") {
        publications.delete(key);
      } else if (
        change?.type === "submit" &&
        (!existing || existing.outcome?.status === "refused")
      ) {
        const action = change.action;
        const issue = { id: "I_published", url: "https://github.com/HorebZ/Planche/issues/900" };
        publications.set(key, { action, outcome: null });

        setTimeout(() => {
          if (action.type === "create" && action.repository === "example/required-form") {
            publications.set(key, {
              action,
              outcome: {
                status: "refused",
                message: "This repository requires an issue form.",
                github_url: "https://github.com/example/required-form/issues/new/choose",
              },
            });
            return;
          }
          if (action.type === "convert") {
            const source = boards.get(action.project_id) ?? board;
            const column = source?.columns.find((column) =>
              column.cards.some((card) => card.item_id === action.item_id),
            );
            const index = column?.cards.findIndex((card) => card.item_id === action.item_id) ?? -1;
            const draft = column?.cards[index];
            if (column && draft?.kind === "draft") {
              column.cards[index] = {
                ...draft,
                ...issue,
                kind: "issue",
                repo: "HorebZ/Planche",
                number: 900,
                state: "open",
                labels: [],
              };
              void changed(action.project_id);
            }
          }
          if (action.type === "create" && action.parent_id) {
            const child = {
              ...issue,
              title: action.title,
              number: 900,
              repository: action.repository,
            };
            subIssues.set(action.parent_id, [...(subIssues.get(action.parent_id) ?? []), child]);
            void emit("issue-changed", {
              account: args.account,
              content: action.parent_id,
              error: null,
              sub_issues_changed: true,
            });
          }
          publications.set(key, { action, outcome: { status: "published", issue, added: false } });
        }, 100);
      } else if (change?.type === "add" && existing?.outcome && "issue" in existing.outcome) {
        const { issue } = existing.outcome;
        publications.set(key, {
          action: { type: "add_to_project", project_id: change.project_id, issue },
          outcome:
            existing.outcome.status === "add_failed"
              ? { status: "published", issue, added: true }
              : { status: "add_failed", issue, message: "Could not add the issue to the Project." },
        });
      }

      return structuredClone(publications.get(key) ?? null);
    },
    dispatch_issue_intent: (args) => {
      const intent = args.intent as IssueIntent;
      if (intent.type === "change_dependency") {
        const { content_id: content, change } = intent;
        const dependent = change.direction === "blocked_by" ? content : change.other;
        const blocker = change.direction === "blocked_by" ? change.other : content;
        pendingDependencies.add(content);
        setTimeout(() => {
          const refused = scenario === "dependencies-refused";
          if (!refused) {
            dependencies = dependencies.filter(
              (pair) => pair.dependent !== dependent || pair.blocker !== blocker,
            );
            if (change.add) {
              dependencies.push({ dependent, blocker });
            }
          }
          pendingDependencies.delete(content);
          void emit("issue-changed", {
            account: args.account,
            content,
            dependencies_changed: true,
            error: refused ? "GitHub refused this dependency change" : null,
          });
        }, 320);
        return { type: "accepted", seq: ++dispatchSeq };
      }
      if (intent.type === "set_organization_priority") {
        const content = intent.content_id;
        pendingPriorities.add(content);
        setTimeout(() => {
          organizationPriorities.set(content, intent.to);
          pendingPriorities.delete(content);
          void emit("issue-changed", { account: args.account, content });
        }, 250);
        return { type: "accepted", seq: ++dispatchSeq };
      }
      if (intent.type === "edit_labels") {
        const { content_id: content, add, remove } = intent;
        pendingLabels.add(content);
        setTimeout(() => {
          for (const source of [board, ...boards.values()]) {
            for (const card of source?.columns.flatMap((column) => column.cards) ?? []) {
              if (card.kind === "issue" && card.id === content) {
                card.labels = applyLabels(card.labels, add, remove);
              }
            }
          }
          for (const { issue } of repositorySource) {
            if (issue.id === content) {
              issue.labels = applyLabels(issue.labels, add, remove);
            }
          }
          pendingLabels.delete(content);
          void emit("issue-changed", { account: args.account, content, labels: "updated" });
        }, 400);
        return { type: "accepted", seq: ++dispatchSeq };
      }
      if (intent.type === "set_state") {
        pendingStates.add(intent.content_id);
        setTimeout(() => void changeState(intent.content_id, intent.target), 400);
        return { type: "accepted", seq: ++dispatchSeq };
      }
      if (intent.type === "delete_issue") {
        const content = intent.content_id;
        if (!issueFor(content).permissions?.delete || pendingDeletions.has(content)) {
          return { type: "rejected", error: { kind: "Invalid", message: "Deletion unavailable." } };
        }
        pendingDeletions.add(content);
        setTimeout(() => {
          pendingDeletions.delete(content);
          const deleted = scenario !== "issue-deletion-refused";
          const items: string[] = [];
          if (deleted) {
            deletedIssues.add(content);
            for (const source of [board, ...boards.values()]) {
              for (const column of source?.columns ?? []) {
                column.cards = column.cards.filter((card) => {
                  if (card.kind === "issue" && card.id === content) {
                    items.push(card.item_id);
                    return false;
                  }
                  return true;
                });
              }
            }
          }
          void emit("issue-changed", {
            account: args.account,
            content,
            deleted: deleted ? items : null,
            sub_issues_changed: deleted,
            error: deleted ? null : "GitHub refused deletion",
          });
        }, 200);

        return { type: "accepted", seq: ++dispatchSeq };
      }
      if (intent.type === "change_sub_issue") {
        const { content_id: parent, change } = intent;
        const original = subIssues.get(parent) ?? [];
        const child = references.find((issue) => issue.id === change.child);
        if (!child || subIssuePending.has(parent)) {
          return {
            type: "rejected",
            error: { kind: "Invalid", message: "Sub-issue change unavailable." },
          };
        }
        subIssuePending.add(parent);

        setTimeout(() => {
          if (scenario === "rollback") {
            subIssuePending.delete(parent);
            void emit("issue-changed", {
              account: args.account,
              content: parent,
              error: "GitHub refused the sub-issue change",
              sub_issues_changed: true,
            });
            return;
          }
          const children = original.filter((issue) => issue.id !== child.id);
          if (change.type === "attach") {
            if (change.expected_parent) {
              subIssues.set(
                change.expected_parent,
                (subIssues.get(change.expected_parent) ?? []).filter(
                  (issue) => issue.id !== child.id,
                ),
              );
            }
            children.push(child);
          } else if (change.type === "move") {
            const anchor = children.findIndex((issue) => issue.id === change.anchor);
            children.splice(anchor + (change.before ? 0 : 1), 0, child);
          }
          subIssues.set(parent, children);
          subIssuePending.delete(parent);
          void emit("issue-changed", {
            account: args.account,
            content: parent,
            error: null,
            sub_issues_changed: true,
          });
        }, 100);

        return { type: "accepted", seq: ++dispatchSeq };
      }
      if (intent.type === "update_body") {
        if (descriptionDenied || !issueFor(intent.content_id).permissions?.update) {
          return { type: "rejected", error: { kind: "Invalid", message: "Editing unavailable" } };
        }

        const key = `${args.account}:${intent.content_id}`;
        const description = issueDescription({ body: intent.body, pending: true });
        descriptions.set(key, description);
        void emit("issue-changed", {
          account: args.account,
          content: intent.content_id,
          error: null,
        });

        if (scenario !== "offline") {
          setTimeout(() => {
            if (auth.id !== args.account) {
              return;
            }

            descriptions.set(key, { ...description, pending: false });
            void emit("issue-changed", {
              account: args.account,
              content: intent.content_id,
              error: null,
            });
          }, 300);
        }

        return { type: "accepted", seq: ++dispatchSeq };
      }

      if (intent.type !== "add_comment" || !intent.body.trim() || descriptionDenied) {
        return { type: "rejected", error: { kind: "Invalid", message: "Commenting unavailable" } };
      }
      const key = `${args.account}:${intent.content_id}`;
      const submissions = comments.get(key) ?? [];
      const existing = submissions.find((comment) => comment.request_id === intent.request_id);
      if (existing && existing.status !== "failed") {
        return { type: "accepted", seq: commentSequences.get(intent.request_id) };
      }
      const comment: CommentSubmission = {
        request_id: intent.request_id,
        body: intent.body,
        status: "queued",
        error: null,
        entry: null,
      };
      comments.set(key, [
        ...submissions.filter((saved) => saved.request_id !== intent.request_id),
        comment,
      ]);
      const seq = ++dispatchSeq;
      commentSequences.set(intent.request_id, seq);
      void emit("issue-changed", {
        account: args.account,
        content: intent.content_id,
        error: null,
      });
      if (scenario !== "offline") {
        const refused = failNextComment;
        failNextComment = false;
        setTimeout(async () => {
          if (auth.id !== args.account) {
            return;
          }
          comment.status = refused ? "failed" : "sent";
          comment.error = refused ? "GitHub refused this comment. Your text is saved." : null;
          if (!refused) {
            const activity = activities.get(key) ?? issueActivity();
            comment.entry = {
              id: `IC_${intent.request_id}`,
              kind: "comment",
              author: auth.login,
              created_at: new Date().toISOString(),
              body: intent.body,
              subject: null,
            };
            activities.set(key, { ...activity, entries: [...activity.entries, comment.entry] });
          }
          await emit("issue-changed", {
            account: args.account,
            content: intent.content_id,
            error: comment.error,
          });
        }, 300);
      }
      return { type: "accepted", seq };
    },
    cached_issue_description: (args) =>
      descriptions.get(`${args.account}:${args.content}`) ??
      (scenario === "offline" ? issueDescription() : null),
    cached_issue_activity: (args) =>
      activities.get(`${args.account}:${args.content}`) ??
      (scenario === "offline" ? issueActivity() : null),
    refresh_issue_activity: (args) => {
      if (descriptionDenied) {
        return null;
      }

      return activities.get(`${args.account}:${args.content}`) ?? issueActivity();
    },
    refresh_issue_description: async (args) => {
      const key = `${args.account}:${args.content}`;

      if (scenario === "description-loading") {
        return new Promise(() => {});
      }

      if (scenario === "offline" || descriptionError) {
        throw {
          kind: scenario === "offline" ? "Network" : "GitHub",
          message: "Description request failed",
        } satisfies AppError;
      }

      if (descriptionDenied) {
        descriptions.delete(key);

        return null;
      }

      const description =
        descriptions.get(key) ??
        issueDescription({
          body:
            scenario === "markdown"
              ? MARKDOWN_BODY
              : `Description for ${args.content}\n\nDetails loaded on demand.`,
        });
      descriptions.set(key, description);

      return description;
    },
    // Queue locally before sending in the background.
    dispatch_intent: (args) => {
      const intent = args.intent as Intent;
      if (intent.type === "set_project_priority") {
        const key = `${intent.project_id}:${intent.item_id}`;
        pendingPriorities.add(key);
        setTimeout(() => {
          projectPriorities.set(key, intent.to);
          pendingPriorities.delete(key);
          void changed(intent.project_id);
        }, 250);
        return { type: "accepted", seq: ++dispatchSeq };
      }
      const before = boards.get(intent.project_id) ?? board;
      const save = (value: Board) => {
        if (boards.has(intent.project_id)) {
          boards.set(intent.project_id, value);
        } else {
          board = value;
        }
      };

      if (!before) {
        throw new Error("mockBackend: no board to move a card on");
      }

      const pending = (b: Board, value: boolean): Board => ({
        ...b,
        columns: b.columns.map((c) => ({
          ...c,
          cards: c.cards.map((card) =>
            card.item_id === intent.item_id ? { ...card, pending: value } : card,
          ),
        })),
      });

      const sourceColumn = before.columns.find((column) =>
        column.cards.some((card) => card.item_id === intent.item_id),
      );
      const card = sourceColumn?.cards.find((card) => card.item_id === intent.item_id);
      const mapped =
        intent.type === "move_card" &&
        sourceColumn?.option_id !== intent.to &&
        card?.kind === "issue"
          ? mappings
              .get(`${auth.id}:${intent.project_id}`)
              ?.find((entry) => entry.field_id === intent.field_id && entry.option_id === intent.to)
          : undefined;
      save(pending(applyIntent(before, intent), true));

      if (scenario !== "offline") {
        setTimeout(
          async () => {
            if (scenario === "rollback") {
              const edited = applyIntent(before, intent);

              save(
                intent.type === "update_draft"
                  ? {
                      ...edited,
                      columns: edited.columns.map((column) => ({
                        ...column,
                        cards: column.cards.map((card) =>
                          card.item_id === intent.item_id && card.kind === "draft"
                            ? {
                                ...card,
                                pending: false,
                                edit_error: "PLANCHE_FAULT=fail_mutations",
                              }
                            : card,
                        ),
                      })),
                    }
                  : before,
              );
              await emit("mutation-failed", { intent, message: "PLANCHE_FAULT=fail_mutations" });
            } else if (intent.type === "add_existing") {
              const next = structuredClone(boards.get(intent.project_id) ?? board ?? before);
              let card = next.columns
                .flatMap((column) => column.cards)
                .find((card) => "id" in card && card.id === intent.content_id);
              if (!card && intent.content_id === externalPullRequest.id) {
                card = {
                  ...externalPullRequest,
                  position: next.columns.reduce((count, column) => count + column.cards.length, 0),
                };
                next.columns[0].cards.push(card);
              }
              save(
                card && intent.status
                  ? applyIntent(next, {
                      type: "move_card",
                      project_id: intent.project_id,
                      item_id: card.item_id,
                      field_id: intent.status.field_id,
                      to: intent.status.option_id,
                      placement: "keep",
                    })
                  : next,
              );
            } else {
              save(pending(boards.get(intent.project_id) ?? board ?? before, false));
              if (mapped && card?.kind === "issue") {
                await changeState(card.id, mapped.target);
              }
            }

            await changed(intent.project_id);
            // A refused move fails at once, like PLANCHE_FAULT=fail_mutations; an accepted one takes a moment.
          },
          scenario === "rollback" ? 0 : 300,
        );
      }

      return { type: "accepted", seq: ++dispatchSeq };
    },
    list_assignable_users: () =>
      Object.entries(people).map(([who, login]) => user({ id: `U_${who}`, login })),
    refresh_project: async () => {
      if (scenario === "refresh-error" && calls.refresh_project === 1) {
        throw { kind: "Network", message: "Could not start synchronization" } satisfies AppError;
      }

      if (
        ["sync-error", "rate-limited", "uncached-sync-error", "refresh-error"].includes(scenario)
      ) {
        status = { ...status, state: { type: "idle" }, retry_at: null, last_sync_at: Date.now() };
        board ??= mockupBoard();
        await emit("sync-status", status);
        await changed();
      }

      return { project: PROJECT, items: 17, cost: 4, usage: {}, changes: [] };
    },
    sync_status: () => status,
    get_sync_prefs: () => prefs,
    set_sync_prefs: (args) => {
      prefs = args.prefs as SyncPrefs;

      return prefs;
    },
    perf_mark: () => null,
  };

  mockIPC(
    (cmd, args) => {
      calls[cmd] = (calls[cmd] ?? 0) + 1;

      // Window and opener plugin calls succeed without effect.
      if (cmd.startsWith("plugin:")) {
        return null;
      }

      const handler = handlers[cmd];

      if (!handler) {
        throw new Error(`mockBackend: no handler for ${cmd}`);
      }

      return handler((args ?? {}) as Record<string, unknown>);
    },
    { shouldMockEvents: true },
  );
  const backend = {
    setDependencyBoardOffline: (offline: boolean) => {
      dependencyBoardOffline = offline;
    },
    setRepositoryOffline: (offline: boolean) => {
      repositoryOffline = offline;
    },
    renameRepository: (id: string, fullName: string) => {
      const repository = repositoryMetadata.find((repository) => repository.id === id);
      if (repository) {
        repository.full_name = fullName;
        repository.url = `https://github.com/${fullName}`;
      }
    },
    removeRepositoryAccess: (id: string) => {
      const index = repositoryMetadata.findIndex((repository) => repository.id === id);
      if (index >= 0) {
        repositoryMetadata.splice(index, 1);
      }
    },
    failNextComment: () => {
      failNextComment = true;
    },
    offerUpdate: async () => {
      update = updateStatus({
        phase: "available",
        release: { version: "0.1.0-alpha.2", notes: "Alpha fixes and improvements." },
      });
      await emit("update-changed", update);
    },
    emit,
    calls,
    getBoard: (project = PROJECT) => boards.get(project) ?? board,
    setBoard: (value: Board) => boards.set(value.project.id, structuredClone(value)),
    restoreDescriptions: () => {
      descriptionError = false;
    },
    denyDescriptions: () => {
      descriptionDenied = true;
    },
    unlock: () => unlock?.(),
    setBoardError: (fail: boolean) => {
      boardError = fail;
    },
    restoreProjects: () => {
      projectError = false;
      projectList = structuredClone(projects);
    },
  };

  Object.assign(window, { __planche: backend });

  return backend;
}
