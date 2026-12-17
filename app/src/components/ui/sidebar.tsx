import { ChevronDown, Plus, Search } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import { Kbd } from "@/components/ui/kbd";
import { AppIcon } from "@/components/ui/onboarding";
import { Spinner } from "@/components/ui/spinner";
import type { StatusKey } from "@/components/ui/status";
import { shortcutLabel } from "@/keyboard/shortcuts";
import { cn } from "@/lib/cn";
import { isMac } from "@/lib/platform";

export type ProjectTone =
  | StatusKey
  | "accent"
  | "danger"
  | "lime"
  | "teal"
  | "cyan"
  | "blue"
  | "indigo"
  | "pink";

/** GitHub projects have no color, so each takes a default tone from its number. */
export const defaultProjectTones = [
  "blue",
  "doing",
  "danger",
  "done",
  "cyan",
  "review",
  "lime",
  "accent",
  "indigo",
  "pink",
  "teal",
] as const;

export const projectTones: Record<ProjectTone, string> = {
  accent: "bg-project-orange",
  danger: "bg-project-red",
  lime: "bg-project-lime",
  teal: "bg-project-teal",
  cyan: "bg-project-cyan",
  blue: "bg-project-blue",
  indigo: "bg-project-indigo",
  pink: "bg-project-pink",
  backlog: "bg-project-gray",
  draft: "bg-project-gray",
  todo: "bg-project-gray",
  doing: "bg-project-yellow",
  progress: "bg-project-yellow",
  review: "bg-project-purple",
  done: "bg-project-green",
  cancelled: "bg-project-gray",
  deleted: "bg-project-gray",
};

const rowClass =
  "flex w-full items-center rounded-md border-0 text-left outline-none transition-colors focus-visible:shadow-ring";

/** macOS reserves space for the native traffic lights inside the webview. */
export function Sidebar({ className, ...props }: ComponentProps<"aside">) {
  return (
    <aside
      data-slot="sidebar"
      data-tauri-drag-region
      className={cn(
        "flex h-full w-sidebar shrink-0 flex-col gap-[18px] px-2.5 pb-2.5",
        isMac() ? "pt-[42px]" : "pt-2.5",
        className,
      )}
      {...props}
    />
  );
}

type SidebarAccountProps = ComponentProps<"button"> & { login: string; avatarUrl?: string };

export function SidebarAccount({
  login,
  avatarUrl: _avatarUrl,
  className,
  ...props
}: SidebarAccountProps) {
  return (
    <button
      type="button"
      data-slot="sidebar-account"
      aria-label={`Planche account: ${login}`}
      className={cn(rowClass, "h-7 min-w-0 flex-1 gap-2 px-1 hover:bg-hover", className)}
      {...props}
    >
      <AppIcon
        size={18}
        className="rounded-sm shadow-card"
      />
      <span className="truncate font-semibold">Planche</span>
      <ChevronDown
        className="size-4 text-fg-3"
        aria-hidden
      />
    </button>
  );
}

export function SidebarSearch({ className, ...props }: ComponentProps<"button">) {
  return (
    <button
      type="button"
      data-slot="sidebar-search"
      className={cn(
        rowClass,
        "h-row gap-1.5 bg-hover pr-1 pl-[7px] text-fg-3 shadow-[inset_0_0_0_1px_var(--pl-border)]",
        className,
      )}
      {...props}
    >
      <Search
        className="size-4"
        aria-hidden
      />
      <span className="flex-1">Search or run…</span>
      <Kbd>{shortcutLabel("palette.open")}</Kbd>
    </button>
  );
}

type SidebarGroupProps = ComponentProps<"div"> & { title: string; action?: ReactNode };

export function SidebarGroup({ title, action, className, children, ...props }: SidebarGroupProps) {
  return (
    <div
      data-slot="sidebar-group"
      className={cn("flex flex-col gap-px", className)}
      {...props}
    >
      <div className="flex h-[22px] items-center pr-1 pl-2 font-medium text-[11.5px] text-fg-3">
        <span className="flex-1">{title}</span>
        {action}
      </div>
      {children}
    </div>
  );
}

export function SidebarGroupAction({ className, ...props }: ComponentProps<"button">) {
  return (
    <button
      type="button"
      className={cn(
        "grid size-5 place-items-center rounded-sm outline-none hover:bg-hover focus-visible:shadow-ring",
        className,
      )}
      {...props}
    >
      <Plus
        className="size-4"
        aria-hidden
      />
    </button>
  );
}

type SidebarItemProps = ComponentProps<"button"> & {
  name: string;
  /** The colored square before the name. */
  tone: ProjectTone;
  count?: number;
  active?: boolean;
};

export function SidebarItem({
  name,
  tone,
  count,
  active = false,
  className,
  ...props
}: SidebarItemProps) {
  return (
    <button
      type="button"
      data-slot="sidebar-item"
      data-active={active || undefined}
      aria-current={active ? "page" : undefined}
      className={cn(
        rowClass,
        "h-row gap-2.5 px-2.5 font-medium text-fg-2 hover:bg-hover",
        active && "bg-active text-fg",
        className,
      )}
      {...props}
    >
      <span
        aria-hidden
        data-slot="project-color"
        className={cn("size-2.5 shrink-0 rounded-[3px]", projectTones[tone])}
      />
      <span className="flex-1 truncate">{name}</span>
      {count != null ? <span className="text-[11.5px] text-fg-3 tabular-nums">{count}</span> : null}
    </button>
  );
}

type SidebarLinkProps = ComponentProps<"button"> & {
  name: string;
  icon: ReactNode;
  active?: boolean;
};

/** A view that belongs to no project, such as the pull requests. */
export function SidebarLink({ name, icon, active = false, className, ...props }: SidebarLinkProps) {
  return (
    <button
      type="button"
      data-slot="sidebar-link"
      aria-current={active ? "page" : undefined}
      className={cn(
        rowClass,
        "h-row shrink-0 gap-2.5 px-2.5 font-medium text-fg-2 hover:bg-hover [&_svg]:size-3.5 [&_svg]:shrink-0 [&_svg]:text-fg-3",
        active && "bg-active text-fg",
        className,
      )}
      {...props}
    >
      {icon}
      <span className="flex-1 truncate">{name}</span>
    </button>
  );
}

export type SyncTone = "ok" | "syncing" | "offline";

type SidebarFooterProps = ComponentProps<"div"> & { tone: SyncTone; text: string };

/** The sync state at the bottom of the sidebar. `children` is the trailing button. */
export function SidebarFooter({ tone, text, className, children, ...props }: SidebarFooterProps) {
  return (
    <div
      data-slot="sidebar-footer"
      data-tone={tone}
      className={cn("flex h-7 items-center gap-1.5 pr-0.5 pl-2", className)}
      {...props}
    >
      {tone === "syncing" ? (
        <Spinner size={11} />
      ) : (
        <span
          aria-hidden
          className={cn(
            "size-1.5 shrink-0 rounded-full",
            tone === "ok" ? "bg-success" : "bg-danger",
          )}
        />
      )}
      <span
        className={cn(
          "flex-1 truncate text-[11.5px]",
          tone === "offline" ? "text-danger" : "text-fg-3",
        )}
      >
        {text}
      </span>
      {children}
    </div>
  );
}
