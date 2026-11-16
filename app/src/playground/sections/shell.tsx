import { Settings } from "lucide-react";
import { useState } from "react";
import { AccountMenu } from "@/components/ui/account-menu";
import { AppLockContent } from "@/components/ui/app-lock";
import { BoardErrorCard, EmptyBoardCard, SkeletonColumn } from "@/components/ui/board-states";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { IssueDetail } from "@/components/ui/issue-detail";
import {
  AccountBlock,
  AppIcon,
  GitHubSignIn,
  Logotype,
  OnboardingIntro,
  PersonalTokenOption,
  ProjectAccessState,
  ScopeRow,
} from "@/components/ui/onboarding";
import {
  RepositoryIssueBoard,
  RepositoryIssueFilters,
  RepositoryIssueList,
} from "@/components/ui/repository-issues";
import { RepositoryPickerContent } from "@/components/ui/repository-picker";
import { RepositoryShortcut } from "@/components/ui/repository-shortcut";
import { SettingsDialog } from "@/components/ui/settings";
import {
  type ProjectTone,
  Sidebar,
  SidebarAccount,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupAction,
  SidebarItem,
  SidebarSearch,
} from "@/components/ui/sidebar";
import { SidebarProject } from "@/components/ui/sidebar-project";
import { SidebarRepository } from "@/components/ui/sidebar-repository";
import { Spinner } from "@/components/ui/spinner";
import { SyncIndicator } from "@/components/ui/sync-indicator";
import { repositoryIssueOptions } from "@/ipc/_fixtures/repository-issues.fixtures";
import type { RepositoryIssueFilter } from "@/ipc/bindings.types";
import { shortcutLabel } from "@/keyboard/shortcuts";
import { Row, Section, State } from "../kit";

const settings = (
  <Button
    variant="ghost"
    size="icon"
    aria-label="Sync settings"
    className="size-6 text-fg-3"
  >
    <Settings className="size-[17px]" />
  </Button>
);

export function ShellSection() {
  const [repositoryFilter, setRepositoryFilter] = useState<RepositoryIssueFilter>({
    state: "open",
    milestone: 1,
    labels: ["bug"],
  });
  const [designTone, setDesignTone] = useState<ProjectTone>("review");
  const [hiddenTone, setHiddenTone] = useState<ProjectTone>("todo");

  return (
    <Section
      id="shell"
      title="Sidebar · Sync · Board states · Onboarding"
    >
      {() => (
        <div className="flex flex-col gap-5">
          <State
            label="Repository issues · Open and Closed lists"
            className="w-full"
          >
            <div className="flex flex-wrap items-center gap-1.5">
              <RepositoryIssueFilters
                filter={repositoryFilter}
                options={repositoryIssueOptions()}
                onChange={setRepositoryFilter}
                onSave={() => {}}
              />
            </div>
            <div className="w-full">
              <RepositoryIssueList
                issues={[
                  {
                    id: "open",
                    kind: "issue",
                    state: "open",
                    title: "Browse repository issues",
                    number: 59,
                    repo: "HorebZ/Planche",
                    author: { login: "HorebZ" },
                    createdAt: "2026-10-31T12:00:00Z",
                    updatedAt: "2026-11-05T12:00:00Z",
                    commentCount: 2,
                    pullRequestCount: 1,
                    pullRequest: {
                      number: 70,
                      title: "Browse repository issues",
                      state: "open",
                      is_draft: false,
                    },
                    labels: [{ name: "bug", color: "d73a4a" }],
                    assignees: [],
                  },
                  {
                    id: "closed",
                    kind: "issue",
                    state: "closed",
                    title: "Save sidebar repositories",
                    number: 58,
                    repo: "HorebZ/Planche",
                    author: { login: "HorebZ" },
                    createdAt: "2026-10-31T12:00:00Z",
                    updatedAt: "2026-11-05T12:00:00Z",
                    commentCount: 0,
                    pullRequestCount: 1,
                    pullRequest: {
                      number: 69,
                      title: "Save sidebar repositories",
                      state: "merged",
                      is_draft: false,
                    },
                    labels: [],
                    assignees: [],
                  },
                ]}
                onOpen={() => {}}
              />
            </div>
          </State>
          <State
            label="Bookmarked filter · Double-click or open the menu"
            className="w-sidebar"
          >
            <RepositoryShortcutPreview />
          </State>
          <State
            label="Repository issues · Simulated kanban"
            className="w-full min-w-0 overflow-auto"
          >
            <div className="flex flex-wrap items-center gap-1.5">
              <RepositoryIssueFilters
                filter={{ state: "all", milestone: null, labels: [] }}
                options={{ milestones: [], labels: [] }}
                onChange={() => {}}
                onSave={() => {}}
              />
            </div>
            <div className="h-[340px] w-full min-w-0">
              <RepositoryIssueBoard
                issues={[
                  {
                    id: "blocked",
                    kind: "issue",
                    state: "open",
                    title: "Wait for the API",
                    number: 60,
                    labels: [],
                    assignees: [],
                    blockedBy: 1,
                  },
                  {
                    id: "draft",
                    kind: "issue",
                    state: "open",
                    title: "Prepare an implementation",
                    number: 61,
                    labels: [],
                    assignees: [],
                    pullRequestCount: 1,
                    pullRequest: {
                      number: 70,
                      title: "Work in progress",
                      state: "open",
                      is_draft: true,
                    },
                  },
                  {
                    id: "ready",
                    kind: "issue",
                    state: "open",
                    title: "Browse repository issues",
                    number: 59,
                    labels: [],
                    assignees: [],
                  },
                  {
                    id: "assigned",
                    kind: "issue",
                    state: "open",
                    title: "Build the repository board",
                    number: 62,
                    labels: [],
                    assignees: [{ login: "camille", avatarUrl: "" }],
                  },
                  {
                    id: "review",
                    kind: "issue",
                    state: "open",
                    title: "Review the implementation",
                    number: 63,
                    labels: [],
                    assignees: [],
                    pullRequestCount: 1,
                  },
                  {
                    id: "closed",
                    kind: "issue",
                    state: "closed",
                    title: "Save sidebar repositories",
                    number: 58,
                    labels: [],
                    assignees: [],
                  },
                ]}
                columns={[
                  { status: "backlog", items: ["blocked"] },
                  { status: "ready", items: ["ready"] },
                  { status: "in_progress", items: ["assigned", "draft"] },
                  { status: "review", items: ["review"] },
                  { status: "done", items: ["closed"] },
                ]}
                onOpen={() => {}}
              />
            </div>
            <p className="text-fg-3 text-xs">
              Offline · Partial cache · More pages remain on GitHub
            </p>
          </State>
          <State
            label="Repository kanban · Empty columns"
            className="w-full min-w-0 overflow-auto"
          >
            <div className="h-[340px] w-full min-w-0">
              <RepositoryIssueBoard
                issues={[]}
                columns={[
                  { status: "backlog", items: [] },
                  { status: "ready", items: [] },
                  { status: "in_progress", items: [] },
                  { status: "review", items: [] },
                  { status: "done", items: [] },
                ]}
                onOpen={() => {}}
              />
            </div>
          </State>

          <State
            label="Repository issue detail"
            className="relative h-[400px] overflow-hidden rounded-xl bg-bg shadow-panel"
          >
            <IssueDetail
              itemId="repository-preview"
              item={{
                kind: "issue",
                state: "closed",
                repo: "Planche",
                number: 58,
                title: "Save sidebar repositories",
                labels: [],
                assignees: [],
              }}
              project="HorebZ/Planche"
              status={null}
              githubState="closed"
              editable
              active={false}
              onBack={() => {}}
            />
          </State>
          <Row label="onboarding intro">
            <State
              label="summary"
              className="w-[210px]"
            >
              <OnboardingIntro />
            </State>
          </Row>
          <Row label="app lock">
            {["locked", "unlocking", "cancelled"].map((state) => (
              <State
                key={state}
                label={state}
                className="w-full rounded-xl bg-elevated p-5 shadow-panel"
              >
                <AppLockContent
                  pending={state === "unlocking"}
                  error={
                    state === "cancelled"
                      ? "Authentication cancelled. Try again when you're ready."
                      : undefined
                  }
                  onUnlock={() => {}}
                />
              </State>
            ))}
          </Row>
          <Row label="GitHub sign-in">
            {(["idle", "connecting", "waiting", "copied", "error"] as const).map((state) => (
              <State
                key={state}
                label={state}
                className="w-full rounded-xl bg-elevated p-5"
              >
                <GitHubSignIn
                  pending={state === "connecting" || state === "waiting" || state === "copied"}
                  code={state === "waiting" || state === "copied" ? "ABCD-EFGH" : undefined}
                  copied={state === "copied"}
                  error={state === "error" ? "Authorization declined. Try again." : undefined}
                  connected={false}
                  onSignIn={() => {}}
                  onOpen={() => {}}
                  onCopy={() => {}}
                  onCancel={() => {}}
                />
              </State>
            ))}
          </Row>
          <Row label="personal access token">
            <State
              label="alternative"
              className="w-full"
            >
              <PersonalTokenOption onSelect={() => {}} />
            </State>
          </Row>
          <Row label="sidebar">
            <Sidebar className="h-[360px] rounded-lg">
              <div className="flex flex-col gap-1.5">
                <SidebarAccount login="camille-r" />
                <SidebarSearch />
              </div>
              <SidebarGroup
                title="Projects"
                action={<SidebarGroupAction aria-label="Add project" />}
              >
                <SidebarItem
                  name="Planche — v1.2"
                  tone="done"
                  count={26}
                  active
                />
                <SidebarItem
                  name="Website"
                  tone="todo"
                  count={8}
                />
                <SidebarItem
                  name="A very long project name that overflows"
                  tone="review"
                  data-preview="hover"
                />
                <SidebarItem
                  name="Focused"
                  tone="doing"
                  data-preview="focus"
                />
              </SidebarGroup>
              <span className="flex-1" />
              <SidebarFooter
                tone="ok"
                text="Synced 2 min ago"
              >
                {settings}
              </SidebarFooter>
            </Sidebar>
            <div className="flex w-sidebar flex-col gap-2">
              <State
                label="footer syncing"
                className="w-full"
              >
                <SidebarFooter
                  tone="syncing"
                  text="Syncing…"
                  className="w-full"
                >
                  {settings}
                </SidebarFooter>
              </State>
              <State
                label="footer offline"
                className="w-full"
              >
                <SidebarFooter
                  tone="offline"
                  text="Offline · 1 change pending"
                  className="w-full"
                >
                  {settings}
                </SidebarFooter>
              </State>
            </div>
          </Row>
          <Row label="sidebar repositories">
            <div className="w-sidebar">
              {(["ready", "unavailable", "disabled", "archived"] as const).map((state) => (
                <SidebarRepository
                  key={state}
                  selected={{
                    repository: {
                      id: state,
                      full_name: `planche/${state}`,
                      url: `https://github.com/planche/${state}`,
                      owner_is_org: false,
                      has_issues: state !== "disabled",
                      archived: state === "archived",
                    },
                    unavailable: state === "unavailable",
                  }}
                  onOpen={() => {}}
                  onRemove={() => {}}
                />
              ))}
            </div>
          </Row>
          <Row label="repository picker">
            {(["ready", "loading", "empty", "error", "adding"] as const).map((state) => (
              <State
                key={state}
                label={state}
                className="w-full rounded-xl bg-elevated p-4"
              >
                <RepositoryPickerContent
                  source="personal"
                  onSourceChange={() => {}}
                  search=""
                  onSearchChange={() => {}}
                  reference=""
                  onReferenceChange={() => {}}
                  repositories={
                    state === "loading" || state === "empty"
                      ? []
                      : [
                          {
                            id: "R1",
                            full_name: "HorebZ/Planche",
                            url: "https://github.com/HorebZ/Planche",
                            owner_is_org: false,
                            has_issues: true,
                            archived: false,
                          },
                          {
                            id: "R2",
                            full_name: "planche/disabled",
                            url: "https://github.com/planche/disabled",
                            owner_is_org: true,
                            has_issues: false,
                            archived: false,
                          },
                        ]
                  }
                  selectedIds={[]}
                  loading={state === "loading"}
                  hasMore={state === "ready"}
                  adding={state === "adding" ? "HorebZ/Planche" : null}
                  error={
                    state === "error"
                      ? "Could not load repositories. Check your connection and retry."
                      : null
                  }
                  onMore={() => {}}
                  onAdd={() => {}}
                  onRetry={() => {}}
                />
              </State>
            ))}
          </Row>
          <Row label="sidebar project menus">
            <div className="w-sidebar">
              <SidebarProject
                name="Design system"
                tone={designTone}
                onToneChange={setDesignTone}
                active={false}
                hidden={false}
                onOpen={() => {}}
                onOpenGitHub={() => {}}
                onHide={() => {}}
              />
              <SidebarProject
                name="Hidden project"
                tone={hiddenTone}
                onToneChange={setHiddenTone}
                active={false}
                hidden
                onOpen={() => {}}
                onOpenGitHub={() => {}}
                onHide={() => {}}
              />
            </div>
          </Row>
          <Row label="settings">
            <SettingsPreview />
          </Row>
          <Row label="toolbar sync indicator">
            <State label="idle">
              <SyncIndicator state="idle" />
            </State>
            <State label="syncing">
              <SyncIndicator
                state="busy"
                label="Syncing 3 of 5…"
              />
            </State>
            <State label="loading">
              <SyncIndicator
                state="busy"
                label="Loading 142 items…"
              />
            </State>
            <State label="offline">
              <SyncIndicator state="offline" />
            </State>
            <State label="quota">
              <SyncIndicator
                state="offline"
                label="Rate limited by GitHub"
              />
            </State>
            <State label="sync error">
              <SyncIndicator
                state="offline"
                label="Token rejected by GitHub"
              />
            </State>
            <State label="unknown">
              <SyncIndicator state="unknown" />
            </State>
          </Row>
          <Row label="board states">
            <State label="error without cache">
              <BoardErrorCard
                message="Could not read the local cache"
                pending={false}
                onRetry={() => {}}
                onBack={() => {}}
              />
            </State>
            <State label="retry in progress">
              <BoardErrorCard
                message="Rate limited by GitHub"
                pending
                onRetry={() => {}}
                onBack={() => {}}
              />
            </State>
            <State label="5a skeleton column">
              <SkeletonColumn cards={3} />
            </State>
            <State label="5d empty board">
              <EmptyBoardCard />
            </State>
          </Row>
          <Row label="onboarding">
            <State label="icon and logotype">
              <div className="flex flex-col gap-3">
                <AppIcon />
                <Logotype />
              </div>
            </State>
            <div className="flex w-[380px] flex-col gap-3">
              <State
                label="token checking"
                className="w-full"
              >
                <Input
                  mono
                  className="h-[34px] w-full"
                  data-preview="focus"
                  defaultValue="ghp_7Hq2••••••••••8f2c"
                  suffix={
                    <span className="flex items-center gap-1.5 text-fg-3 text-xs">
                      <Spinner size={11} />
                      Checking…
                    </span>
                  }
                />
              </State>
              <State
                label="token invalid"
                className="w-full"
              >
                <Input
                  mono
                  invalid
                  className="h-[34px] w-full"
                  defaultValue="ghp_wrong"
                />
              </State>
              <State
                label="account"
                className="w-full"
              >
                <AccountBlock
                  login="camille-r"
                  projects={5}
                  className="w-full"
                />
              </State>
              <State
                label="scopes"
                className="w-full"
              >
                <div className="flex flex-col gap-0.5">
                  <ScopeRow
                    name="repo"
                    why="Read issues and pull requests"
                    state="ok"
                  />
                  <ScopeRow
                    name="read:org"
                    why="List your organizations"
                    state="checking"
                  />
                  <ScopeRow
                    name="project"
                    why="Read and move project cards"
                    state="missing"
                  />
                  <ScopeRow
                    name="project"
                    why="Not checked yet"
                    state="idle"
                  />
                </div>
              </State>
            </div>
          </Row>
          <Row label="project access">
            {(["empty", "error", "sso"] as const).map((state) => (
              <State
                key={state}
                label={state}
                className="w-full"
              >
                <ProjectAccessState
                  state={state}
                  message={
                    state === "error"
                      ? "GitHub returned 403. Check your access and retry."
                      : "acme-sso"
                  }
                  pending={false}
                  onRetry={() => {}}
                  onAuthorize={() => {}}
                />
              </State>
            ))}
            <State
              label="retrying"
              className="w-full"
            >
              <ProjectAccessState
                state="empty"
                pending
                onRetry={() => {}}
                onAuthorize={() => {}}
              />
            </State>
          </Row>
        </div>
      )}
    </Section>
  );
}

function SettingsPreview() {
  const [open, setOpen] = useState(false);
  const [theme, setTheme] = useState<"system" | "light" | "dark">("system");
  const [highContrast, setHighContrast] = useState(false);
  const [interval, setInterval] = useState("five_minutes");
  const [wake, setWake] = useState(true);

  return (
    <>
      <AccountMenu
        login="camille-r"
        mode="oauth"
        accounts={[
          { id: "U_CR", login: "camille-r", avatar_url: null, mode: "oauth", active: true },
          { id: "U_WORK", login: "camille-work", avatar_url: null, mode: "pat", active: false },
        ]}
        onSwitch={() => {}}
        onAdd={() => {}}
        onSignOut={() => {}}
      />
      <Button onClick={() => setOpen(true)}>Open settings</Button>
      <SettingsDialog
        onCheckUpdates={() => {}}
        open={open}
        onOpenChange={setOpen}
        login="camille-r"
        mode="oauth"
        accounts={[
          { id: "U_CR", login: "camille-r", avatar_url: null, mode: "oauth", active: true },
          { id: "U_WORK", login: "camille-work", avatar_url: null, mode: "pat", active: false },
        ]}
        onSwitchAccount={() => {}}
        onAddAccount={() => {}}
        interval={interval}
        onIntervalChange={setInterval}
        onWake={wake}
        onWakeChange={setWake}
        theme={theme}
        onThemeChange={setTheme}
        highContrast={highContrast}
        onHighContrastChange={setHighContrast}
        onSignOut={() => {}}
        shortcuts={[{ label: "Command palette", keys: shortcutLabel("palette.open") }]}
      />
    </>
  );
}

function RepositoryShortcutPreview() {
  const [name, setName] = useState("Filtre 1");

  return (
    <RepositoryShortcut
      name={name}
      onOpen={() => {}}
      onRename={async (name) => {
        setName(name.trim());
        return true;
      }}
      onDuplicate={() => {}}
      onRemove={() => {}}
    />
  );
}
