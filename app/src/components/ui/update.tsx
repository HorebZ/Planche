import { Download, RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import type { UpdateStatus } from "@/ipc/bindings.types";
import { cn } from "@/lib/cn";

export function UpdateIndicator({
  status,
  onClick,
}: {
  status: UpdateStatus;
  onClick: () => void;
}) {
  const phase = status.phase;
  const checking = phase === "checking";
  const available = Boolean(status.release) && !checking;
  const label = checking
    ? "Checking for updates…"
    : phase === "downloading"
      ? "Downloading update…"
      : phase === "installing"
        ? "Installing update…"
        : available
          ? `Planche ${status.release?.version} available`
          : phase === "error"
            ? "Update check failed"
            : "Check for updates";

  return (
    <Button
      variant="ghost"
      size="icon"
      aria-label={label}
      title={label}
      aria-busy={checking || phase === "downloading" || phase === "installing"}
      disabled={checking || phase === "installing"}
      onClick={onClick}
      className="relative size-6 text-fg-3 hover:text-fg disabled:bg-transparent"
      data-slot="update-indicator"
    >
      {available ? (
        <Download
          className="size-[17px]"
          aria-hidden
        />
      ) : (
        <RefreshCw
          className={cn("size-[17px]", checking && "animate-pl-spin")}
          aria-hidden
        />
      )}
      {available ? (
        <span
          aria-hidden
          data-slot="update-badge"
          className="absolute top-0.5 right-0.5 size-1.5 rounded-full bg-primary ring-2 ring-bg-sunken"
        />
      ) : null}
    </Button>
  );
}

export function UpdateContent({
  status,
  blocked,
  onCheck,
  onInstall,
  onClose,
}: {
  status: UpdateStatus;
  blocked: boolean;
  onCheck: () => void;
  onInstall: () => void;
  onClose: () => void;
}) {
  const manual = status.kind !== "automatic";
  const labels = {
    idle: "Check for updates.",
    checking: "Checking for updates…",
    current: "You’re up to date.",
    available: `Planche ${status.release?.version ?? ""} is available.`,
    downloading: "Downloading update…",
    ready: manual ? "Your verified download is ready." : "Your update is ready to install.",
    installing: "Installing update…",
    error: "The update could not complete.",
  };
  const busy =
    status.phase === "checking" || status.phase === "downloading" || status.phase === "installing";

  return (
    <div className="flex flex-col gap-4">
      <p className="text-fg-3 text-sm">
        Installed version {status.current_version} ·{" "}
        {status.current_version.includes("-") ? "Alpha" : "Stable"} channel
      </p>
      {status.release ? (
        <p className="font-medium tabular-nums">
          {status.current_version} → {status.release.version}
        </p>
      ) : null}
      <p
        role="status"
        className="font-medium"
      >
        {labels[status.phase]}
      </p>
      {status.error ? (
        <p
          role="alert"
          className="text-danger text-sm"
        >
          {status.error}
        </p>
      ) : null}
      {status.release?.notes ? (
        <p className="max-h-48 overflow-y-auto whitespace-pre-wrap text-fg-2 text-sm">
          {status.release.notes}
        </p>
      ) : null}
      {busy ? (
        <Progress
          aria-label={labels[status.phase]}
          className="w-full"
          value={
            status.phase === "downloading" && status.total
              ? (status.received / status.total) * 100
              : undefined
          }
        />
      ) : null}
      {status.phase === "downloading" ? (
        <p className="text-fg-3 text-xs tabular-nums">
          {(status.received / 1048576).toFixed(1)} MB downloaded
        </p>
      ) : null}
      {status.phase === "available" || status.phase === "ready" ? (
        <p className="text-fg-2 text-sm">
          {blocked && !manual
            ? "Finish or discard your draft before restarting."
            : "Your account, preferences and queued actions will be kept."}
        </p>
      ) : null}
      {manual && (status.phase === "available" || status.phase === "ready") ? (
        <p className="text-fg-2 text-sm">
          {status.kind === "deb"
            ? "After downloading, close Planche and install the .deb with your package manager."
            : "After downloading, close Planche and replace your previous AppImage with the new one."}
        </p>
      ) : null}
      {status.download_path ? (
        <p className="select-text break-all text-fg-3 text-xs">{status.download_path}</p>
      ) : null}
      <div className="flex justify-end gap-2">
        <Button
          variant="ghost"
          disabled={status.phase === "installing"}
          onClick={onClose}
        >
          {status.phase === "current" || status.phase === "idle" ? "Close" : "Later"}
        </Button>
        {status.phase === "available" || status.phase === "ready" ? (
          <Button
            variant="primary"
            disabled={blocked && !manual}
            onClick={onInstall}
          >
            {manual
              ? status.phase === "ready"
                ? "Open download folder"
                : "Download verified update"
              : "Install and restart"}
          </Button>
        ) : !busy ? (
          <Button onClick={onCheck}>
            {status.phase === "error" ? "Try again" : "Check for updates"}
          </Button>
        ) : null}
      </div>
    </div>
  );
}
