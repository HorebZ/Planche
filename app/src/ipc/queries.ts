import { QueryClient, queryOptions, useMutation, useQuery } from "@tanstack/react-query";
import { cardRect } from "@/board/flip";
import { notify } from "@/components/ui/toast";
import { useRepositoryViews } from "@/stores/repository-views";
import { useUi } from "@/stores/ui";
import { describe, verbs } from "@/undo/inverse";
import {
  type AuthStatus,
  type Board,
  commands,
  events,
  type Intent,
  type ProjectId,
  type PullRequestAction,
  type SyncPrefs,
  type SyncStatus,
  type ViewId,
} from "./bindings.types";

type Gate = {
  preparation: number;
  generation: number;
  sending: Set<object>;
  tail: Promise<void>;
  wake: Set<() => void>;
};

const coordination = new WeakMap<
  QueryClient,
  { accountEpoch: number; gates: Map<ProjectId, Gate> }
>();

function state(client: QueryClient) {
  let value = coordination.get(client);

  if (!value) {
    value = { accountEpoch: 0, gates: new Map() };
    coordination.set(client, value);
  }

  return value;
}

function gateFor(client: QueryClient, projectId: ProjectId) {
  const gates = state(client).gates;
  let gate = gates.get(projectId);

  if (!gate) {
    gate = {
      preparation: 0,
      generation: 0,
      sending: new Set(),
      tail: Promise.resolve(),
      wake: new Set(),
    };
    gates.set(projectId, gate);
  }

  return gate;
}

export function boardAccountEpoch(client: QueryClient) {
  return state(client).accountEpoch;
}

export function reconcileBoard(client: QueryClient, projectId: ProjectId, epoch: number) {
  if (boardAccountEpoch(client) !== epoch) {
    return;
  }

  const gate = gateFor(client, projectId);

  gate.generation++;

  for (const wake of gate.wake) {
    wake();
  }

  void client.invalidateQueries({ queryKey: ["board", projectId] });
}

export function beginBoardWrite(
  client: QueryClient,
  projectId: ProjectId,
  prepareAndSend: () => void,
) {
  const accountEpoch = boardAccountEpoch(client);
  const gate = gateFor(client, projectId);
  const token = {};
  let preparation = 0;

  gate.sending.add(token);
  gate.generation++;

  const release = () => {
    if (gate.sending.delete(token)) {
      reconcileBoard(client, projectId, accountEpoch);
    }
  };

  const prepared = gate.tail.then(async () => {
    // An old account's queued write must not cancel the new account's reads.
    if (boardAccountEpoch(client) !== accountEpoch) {
      throw new Error("Account changed before sending");
    }

    // Preserve optimism and keep cancellation out of the visible query error.
    await client.cancelQueries({ queryKey: ["board", projectId] }, { revert: false, silent: true });

    if (boardAccountEpoch(client) !== accountEpoch) {
      throw new Error("Account changed before sending");
    }

    preparation = ++gate.preparation;
    prepareAndSend();
  });

  gate.tail = prepared.catch(release);

  // Structural sharing can preserve a reference across separate optimistic writes.
  return {
    accountEpoch,
    prepared,
    release,
    ownsProjection: () => preparation > 0 && preparation === gate.preparation,
  };
}

function waitForBoard(gate: Gate, signal: AbortSignal): Promise<void> {
  signal.throwIfAborted();

  if (!gate.sending.size) {
    return Promise.resolve();
  }

  return new Promise((resolve, reject) => {
    const cleanup = () => {
      gate.wake.delete(wake);
      signal.removeEventListener("abort", abort);
    };
    const wake = () => {
      cleanup();
      resolve();
    };
    const abort = () => {
      cleanup();
      reject(signal.reason);
    };

    gate.wake.add(wake);
    signal.addEventListener("abort", abort, { once: true });
  });
}

/** The cache in Rust is the source of truth, so queries refetch on events, not on a timer. */
export function createQueryClient() {
  const client = new QueryClient({
    defaultOptions: {
      queries: { staleTime: Number.POSITIVE_INFINITY, retry: false, refetchOnWindowFocus: false },
    },
  });
  let identity: string | null = null;

  client.getQueryCache().subscribe((event) => {
    if (event.query.queryKey.length !== 1 || event.query.queryKey[0] !== "auth") {
      return;
    }

    const auth = client.getQueryData<AuthStatus>(["auth"]);
    const next = auth?.id ? `${auth.id}:${auth.mode}` : null;

    if (next === identity) {
      return;
    }

    identity = next;
    useRepositoryViews.getState().close();

    const current = state(client);

    current.accountEpoch++;
    for (const family of [
      "accounts",
      "projects",
      "project",
      "sync-status",
      "repositories",
      "repository",
      "repository-catalog",
      "repository-issues",
      "repository-options",
      "repository-shortcuts",
      "issue-publication",
      "sub-issues",
      "issue-dependencies",
      "dependency-board",
      "issue-deletion",
      "issue-labels",
      "issue-state",
      "organization-priority",
      "issue-status-mapping",
    ]) {
      void client.cancelQueries({ queryKey: [family] }, { revert: false, silent: true });
      client.removeQueries({ queryKey: [family] });
    }
    void client.cancelQueries({ queryKey: ["board"] }, { revert: false, silent: true });
    client.removeQueries({ queryKey: ["board"] });
    void client.cancelQueries({ queryKey: ["issue-description"] }, { revert: false, silent: true });
    client.removeQueries({ queryKey: ["issue-description"] });
    void client.cancelQueries({ queryKey: ["issue-comments"] }, { revert: false, silent: true });
    client.removeQueries({ queryKey: ["issue-comments"] });
    void client.cancelQueries({ queryKey: ["issue-activity"] }, { revert: false, silent: true });
    client.removeQueries({ queryKey: ["issue-activity"] });
    void client.cancelQueries({ queryKey: ["issue"] }, { revert: false, silent: true });
    client.removeQueries({ queryKey: ["issue"] });

    for (const gate of current.gates.values()) {
      for (const wake of gate.wake) {
        wake();
      }
    }

    current.gates.clear();
    void client.cancelQueries({ queryKey: ["current-project"] }, { revert: false, silent: true });
    client.setQueryData(["current-project"], null);
    void client.invalidateQueries({ queryKey: ["current-project"] });
    useUi.getState().invalidateUndo();
    useUi.getState().selectProject(null);
  });

  return client;
}

export const queryClient = createQueryClient();

export const pullRequestsQuery = (account: string) =>
  queryOptions({
    queryKey: ["pull-requests", account],
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: async ({ signal }) => {
      const result = await commands.pullRequests(account);
      signal.throwIfAborted();

      return result;
    },
  });

export const pullRequestDetailQuery = (account: string, content: string) =>
  queryOptions({
    queryKey: ["pull-request-detail", account, content],
    networkMode: "always",
    queryFn: async ({ signal }) => {
      const result = await commands.pullRequestDetail(account, content);
      signal.throwIfAborted();

      return result;
    },
  });

export const pullRequestPatchesQuery = (account: string, repository: string, number: number) =>
  queryOptions({
    queryKey: ["pull-request-patches", account, repository, number],
    networkMode: "always",
    queryFn: async ({ signal }) => {
      const result = await commands.pullRequestPatches(account, repository, number);
      signal.throwIfAborted();

      return result;
    },
  });

/** Sends one action to GitHub, then reloads what the action changes. */
export function usePullRequestAction(account: string, content: string) {
  return useMutation({
    networkMode: "always",
    mutationFn: (action: PullRequestAction) => commands.pullRequestAction(account, content, action),
    onSuccess: (_, action) => {
      void queryClient.invalidateQueries({ queryKey: ["pull-request-detail", account, content] });

      // A decision or a state change moves the pull request between the groups of the list.
      if (action.type !== "comment" && action.type !== "reply" && action.type !== "thread") {
        void queryClient.invalidateQueries({ queryKey: ["pull-requests", account] });
      }
    },
    onError: (error) => notify(errorMessage(error), "error"),
  });
}

export const boardQuery = (projectId: ProjectId, viewId: ViewId | null) =>
  queryOptions({
    queryKey: ["board", projectId, viewId],
    queryFn: async ({ client, signal }) => {
      for (;;) {
        const gate = gateFor(client, projectId);

        await waitForBoard(gate, signal);
        signal.throwIfAborted();

        if (gate.sending.size) {
          continue;
        }

        const epoch = boardAccountEpoch(client);
        const generation = gate.generation;

        // A write can begin while getBoard is pending; discard that older result or error.
        try {
          const board = await commands.getBoard(projectId, viewId);

          signal.throwIfAborted();

          if (epoch === boardAccountEpoch(client) && generation === gate.generation) {
            return board;
          }
        } catch (error) {
          signal.throwIfAborted();

          if (epoch === boardAccountEpoch(client) && generation === gate.generation) {
            throw error;
          }
        }
      }
    },
  });

/** Who can be assigned in `repo`. Fetched from GitHub once per session. */
export const assignableUsersQuery = (repo: string) =>
  queryOptions({
    queryKey: ["assignable-users", repo],
    queryFn: () => commands.listAssignableUsers(repo),
  });

export const cachedDescriptionQuery = (account: string, content: string) =>
  queryOptions({
    queryKey: ["issue-description", "github.com", account, content, "cached"],
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: async ({ signal }) => {
      const result = await commands.cachedIssueDescription(account, content);

      signal.throwIfAborted();

      return result;
    },
  });

export const descriptionQuery = (account: string, content: string) =>
  queryOptions({
    queryKey: ["issue-description", "github.com", account, content, "fresh"],
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: async ({ client, signal }) => {
      const result = await commands.refreshIssueDescription(account, content);

      signal.throwIfAborted();
      if (result === null) {
        removeIssueAccess(client, account, content, "issue-description");
      } else {
        client.setQueryData(cachedDescriptionQuery(account, content).queryKey, result);
      }

      return result;
    },
  });

function removeIssueAccess(client: QueryClient, account: string, content: string, source: string) {
  for (const family of ["issue", "issue-description", "issue-activity"]) {
    const key = [family, "github.com", account, content];

    void client.cancelQueries({ queryKey: [...key, "cached"] }, { revert: false, silent: true });

    if (family !== source) {
      void client.cancelQueries({ queryKey: [...key, "fresh"] }, { revert: false, silent: true });
    }

    client.setQueryData([...key, "cached"], null);
    client.setQueryData([...key, "fresh"], family === "issue" ? { status: "unavailable" } : null);
  }

  forgetIssueLabelCatalog(client, account, content);
  const priority = organizationPriorityKey(account, content);
  void client.cancelQueries({ queryKey: priority }, { revert: false, silent: true });
  client.setQueryData(priority, null);
  const comments = ["issue-comments", "github.com", account, content];
  void client.cancelQueries({ queryKey: comments }, { revert: false, silent: true });
  client.setQueryData(comments, []);
  void client.resetQueries({ queryKey: ["sub-issues", account, content] });
  void client.resetQueries({ queryKey: dependencyKey(account, content) });
  void client.invalidateQueries({
    queryKey: ["repository-issues", account],
    predicate: (query) => source === "deletion" || query.queryKey.at(-1) === "cached",
  });
  void client.invalidateQueries({ queryKey: ["board"] });
}

export const issueLabelsKey = (account: string, content: string) =>
  ["issue-labels", account, content] as const;

function forgetIssueLabelCatalog(client: QueryClient, account: string, content: string) {
  const key = issueLabelsKey(account, content);
  void client.cancelQueries({ queryKey: key }, { revert: false, silent: true });
  client.setQueryData([...key, "cached"], { catalog: null, pending: false });
  client.setQueryData([...key, "fresh"], { status: "read_only" });
}

export const dependencyBoardKey = (account: string, source: "project" | "repository", id: string) =>
  ["dependency-board", account, source, id] as const;

export const dependencyKey = (account: string, content: string) =>
  ["issue-dependencies", account, content] as const;

export const organizationPriorityKey = (account: string, content: string) =>
  ["organization-priority", account, content] as const;

export const issueStateKey = (account: string, content: string) =>
  ["issue-state", account, content] as const;

export const issueDeletionKey = (account: string, content: string) =>
  ["issue-deletion", account, content] as const;

function forgetDeletedIssue(
  client: QueryClient,
  account: string,
  content: string,
  itemIds: string[],
) {
  const ui = useUi.getState();
  if (ui.detailId && itemIds.includes(ui.detailId)) {
    ui.closeDetail();
  }
  if (ui.linkedIssue?.content === content) {
    ui.setLinkedIssue(null);
  }
  ui.closeIssueTab(content);
  const undo = ui.undo?.intent;
  if (
    undo &&
    (itemIds.includes(undo.item_id) ||
      (undo.type === "unarchive" && undo.card.kind === "issue" && undo.card.id === content))
  ) {
    ui.invalidateUndo();
  }
  useRepositoryViews.setState((state) => ({
    entries: Object.fromEntries(
      Object.entries(state.entries).map(([key, view]) => [
        key,
        {
          ...view,
          selected: view.selected === content ? null : view.selected,
          detail: view.detail === content ? null : view.detail,
          activeTab: view.activeTab === content ? null : view.activeTab,
          tabs: view.tabs.filter((id) => id !== content),
        },
      ]),
    ),
  }));

  removeIssueAccess(client, account, content, "deletion");
}

export const cachedActivityQuery = (account: string, content: string) =>
  queryOptions({
    queryKey: ["issue-activity", "github.com", account, content, "cached"],
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: async ({ signal }) => {
      const result = await commands.cachedIssueActivity(account, content);

      signal.throwIfAborted();

      return result;
    },
  });

export const activityQuery = (account: string, content: string) =>
  queryOptions({
    queryKey: ["issue-activity", "github.com", account, content, "fresh"],
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: async ({ client, signal }) => {
      const result = await commands.refreshIssueActivity(account, content);

      signal.throwIfAborted();

      if (result === null) {
        removeIssueAccess(client, account, content, "issue-activity");
      } else {
        client.setQueryData(cachedActivityQuery(account, content).queryKey, result);
      }

      return result;
    },
  });

export const cachedIssueQuery = (account: string, content: string) =>
  queryOptions({
    queryKey: ["issue", "github.com", account, content, "cached"],
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: async ({ signal }) => {
      const issue = await commands.cachedIssue(account, content);

      signal.throwIfAborted();

      return issue;
    },
  });

export const commentsQuery = (account: string, content: string) =>
  queryOptions({
    queryKey: ["issue-comments", "github.com", account, content],
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: async ({ signal }) => {
      const result = await commands.cachedIssueComments(account, content);
      signal.throwIfAborted();
      return result;
    },
  });

export const issueQuery = (account: string, content: string) =>
  queryOptions({
    queryKey: ["issue", "github.com", account, content, "fresh"],
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: async ({ client, signal }) => {
      const result = await commands.refreshIssue(account, content);

      signal.throwIfAborted();
      client.setQueryData(
        cachedIssueQuery(account, content).queryKey,
        result.status === "unavailable" ? null : result.issue,
      );

      if (result.status === "unavailable") {
        removeIssueAccess(client, account, content, "issue");
      } else if (result.status === "ready") {
        void client.invalidateQueries({
          queryKey: ["issue-description", "github.com", account, content],
        });
      }

      void client.invalidateQueries({
        queryKey: ["repository-issues", account],
        predicate: (query) => query.queryKey.at(-1) === "cached",
      });
      void client.invalidateQueries({ queryKey: ["board"] });

      return result;
    },
  });

export const projectQuery = (projectId: ProjectId) =>
  queryOptions({ queryKey: ["project", projectId], queryFn: () => commands.getProject(projectId) });

export const authQuery = queryOptions({
  queryKey: ["auth"],
  queryFn: () => commands.authStatus(),
  retryOnMount: false,
  refetchOnReconnect: false,
});
export const projectsQuery = queryOptions({
  queryKey: ["projects"],
  queryFn: () => commands.listProjects(),
});

const cachedProjectsQuery = queryOptions({
  queryKey: ["projects", "cached"],
  queryFn: () => commands.cachedProjects(),
});

export const currentProjectQuery = queryOptions({
  queryKey: ["current-project"],
  queryFn: () => commands.currentProject(),
});
export const syncPrefsQuery = queryOptions({
  queryKey: ["sync-prefs"],
  queryFn: () => commands.getSyncPrefs(),
});
/** Seeded by `sync_status`, then kept current by the `sync-status` event. */
export const syncStatusQuery = queryOptions({
  queryKey: ["sync-status"],
  queryFn: () => commands.syncStatus(),
});

export function useBoard(projectId: ProjectId | null, viewId: ViewId | null) {
  return useQuery({ ...boardQuery(projectId ?? "", viewId), enabled: projectId != null });
}

export function useProject(projectId: ProjectId | null) {
  return useQuery({ ...projectQuery(projectId ?? ""), enabled: projectId != null });
}

export function useAuth() {
  return useQuery(authQuery);
}

/** GitHub's list, with the cached projects until it arrives. It takes seconds with many organizations. */
export function useProjects(enabled = true) {
  const cached = useQuery({ ...cachedProjectsQuery, enabled });
  const listed = useQuery({ ...projectsQuery, enabled });

  return { ...listed, data: listed.data ?? cached.data };
}

export function useCurrentProject() {
  return useQuery(currentProjectQuery);
}

export function useSyncStatus() {
  return useQuery(syncStatusQuery);
}

export function useSyncPrefs() {
  return useQuery(syncPrefsQuery);
}

export function useSetSyncPrefs() {
  return useMutation({
    mutationFn: (prefs: SyncPrefs) => commands.setSyncPrefs(prefs),
    onSuccess: (prefs) => queryClient.setQueryData(syncPrefsQuery.queryKey, prefs),
  });
}

export function useRefresh() {
  return useMutation({ mutationFn: (projectId: ProjectId) => commands.refreshProject(projectId) });
}

export function useOpenProject() {
  return useMutation({
    mutationFn: (projectId: ProjectId) => commands.openProject(projectId),
    onSuccess: (_, projectId) => queryClient.setQueryData(currentProjectQuery.queryKey, projectId),
  });
}

/** The message of a command error, which is an `AppError`. */
export function errorMessage(error: unknown) {
  return typeof error === "object" && error && "message" in error
    ? String(error.message)
    : String(error);
}

function actionDescription(client: QueryClient, intent: Intent) {
  for (const [, board] of client.getQueriesData<Board | null>({
    queryKey: ["board", intent.project_id],
  })) {
    if (board && (intent.type !== "move_card" || board.field.id === intent.field_id)) {
      return describe(board, intent);
    }
  }

  return `${verbs[intent.type]} the card`;
}

/** Keeps the queries in step with the events Rust emits. Returns the unsubscribe function. */
export async function listenToCore(client: QueryClient) {
  // Board changes that arrive while a card is lifted, applied after the drop.
  const deferred = new Set<string>();
  const refresh = (projectId: string) =>
    Promise.all([
      client.invalidateQueries({ queryKey: ["board", projectId] }),
      client.invalidateQueries({ queryKey: ["project", projectId] }),
    ]);
  const stopDrop = useUi.subscribe((state, previous) => {
    if (previous.dragging && !state.dragging) {
      for (const projectId of deferred) {
        refresh(projectId);
      }

      deferred.clear();
    }
  });
  const unlisten = await Promise.all([
    events.boardChanged.listen(({ payload }) => {
      const account = client.getQueryData(authQuery.queryKey)?.id;
      if (account) {
        void client.invalidateQueries({
          queryKey: dependencyBoardKey(account, "project", payload.project_id),
        });
      }
      if (useUi.getState().dragging) {
        deferred.add(payload.project_id);
      } else {
        refresh(payload.project_id);
      }
    }),
    events.syncStatus.listen(({ payload }) => {
      client.setQueryData<SyncStatus>(syncStatusQuery.queryKey, payload);
    }),
    events.issueChanged.listen(({ payload }) => {
      if (client.getQueryData(authQuery.queryKey)?.id !== payload.account) {
        return;
      }

      void client.invalidateQueries({ queryKey: ["dependency-board", payload.account] });
      void client.invalidateQueries({
        queryKey: issueDeletionKey(payload.account, payload.content),
      });
      void client.invalidateQueries({ queryKey: issueStateKey(payload.account, payload.content) });
      void client.invalidateQueries({
        queryKey: organizationPriorityKey(payload.account, payload.content),
      });
      const labels = issueLabelsKey(payload.account, payload.content);
      if (payload.labels === "unavailable") {
        removeIssueAccess(client, payload.account, payload.content, "issue-labels");
      } else if (payload.labels === "read_only") {
        forgetIssueLabelCatalog(client, payload.account, payload.content);
      } else {
        void client.invalidateQueries({
          queryKey: payload.labels === "updated" ? labels : [...labels, "cached"],
        });
      }
      if (payload.labels) {
        void client.invalidateQueries({ queryKey: ["repository-options", payload.account] });
      }
      void client.invalidateQueries({
        queryKey: ["repository-issues", payload.account],
        predicate: (query) =>
          Boolean(payload.labels) ||
          payload.dependencies_changed ||
          payload.state_changed ||
          query.queryKey.at(-1) === "cached",
      });
      if (payload.dependencies_changed || payload.state_changed || payload.deleted) {
        void client.invalidateQueries({ queryKey: ["issue-dependencies", payload.account] });
      }
      if (payload.state_changed) {
        void client.invalidateQueries({ queryKey: ["sub-issues", payload.account] });
      }
      if (payload.deleted) {
        forgetDeletedIssue(client, payload.account, payload.content, payload.deleted);
        notify("Issue deleted on GitHub", "success");
      }

      if (payload.sub_issues_changed) {
        void client.invalidateQueries({ queryKey: ["sub-issues", payload.account] });
        void client.invalidateQueries({ queryKey: ["issue", "github.com", payload.account] });
      }

      void client.invalidateQueries({
        queryKey: ["issue-description", "github.com", payload.account, payload.content],
      });

      void client.invalidateQueries({
        queryKey: ["issue-comments", "github.com", payload.account, payload.content],
      });
      void client.invalidateQueries({
        queryKey: ["issue-activity", "github.com", payload.account, payload.content],
      });

      void client.invalidateQueries({
        queryKey: ["issue", "github.com", payload.account, payload.content],
      });

      for (const query of client.getQueryCache().findAll({ queryKey: ["board"] })) {
        const projectId = query.queryKey[1];

        if (typeof projectId === "string") {
          if (useUi.getState().dragging) {
            deferred.add(projectId);
          } else {
            void refresh(projectId);
          }
        }
      }

      if (payload.error) {
        notify(`Could not update issue: ${payload.error}.`, "error");
      }
    }),
    events.mutationFailed.listen(({ payload }) => {
      if (
        payload.intent.type === "set_project_priority" ||
        payload.partial ||
        payload.intent.type === "add_existing" ||
        payload.intent.type === "remove_from_project"
      ) {
        notify(payload.message, "error");
        return;
      }
      // Rust has dropped the row; the board-changed that follows brings the card back, and
      // the board slides it from where it is now.
      const id = payload.intent.item_id;
      const from = cardRect(id);

      if (from) {
        useUi.getState().setReverting({ id, from });
      }

      notify(`Could not apply: ${actionDescription(client, payload.intent)}. Reverted.`, "error");
    }),
  ]);

  return () => {
    stopDrop();

    for (const stop of unlisten) {
      stop();
    }
  };
}
